# aws-deploy — bank-server on AWS (ECS Fargate, RDS, SQS, S3)

Terraform (OpenTofu-compatible HCL) that runs the **same image** as [examples/docker](../docker) with the **same environment variable names**. Only the values change:

| Variable | Local (Compose) | AWS (this stack) |
|---|---|---|
| `DATABASE_URL` | `postgres://triad:…@postgres:5432/triad` | `postgres://triad@<rds>:5432/triad?sslmode=verify-full&sslrootcert=/etc/ssl/certs/rds-global-bundle.pem` |
| `DATABASE_PASSWORD` | unset (password is in the URL) | injected by ECS from the RDS-managed Secrets Manager secret |
| `TRIAD_EVENTS_QUEUE_URL` | Ministack queue | `aws_sqs_queue.events.url` |
| `TRIAD_EXPORT_BUCKET` | `triad-exports` | generated bucket name |
| `AWS_ENDPOINT_URL` | `http://ministack:4566` | unset (real AWS endpoints) |
| credentials | dummy `test`/`test` | ECS task role (no keys anywhere) |

> **Verification status (2026-12-06): this AWS root has never been applied to a real AWS account.** No AWS credentials were used, and `terraform plan` was not run because it needs credentials.
>
> What *was* run:
>
> - `terraform fmt -check`, `terraform init -backend=false` and `terraform validate` on this root (Terraform 1.14.3, hashicorp/aws 6.74.0, the committed lock). An earlier pass used Terraform 1.17.3 and the same provider lock.
> - `trivy config` (0.77.0) was run before the module split. Its remaining findings are accepted and explained [below](#security-scan-accepted-findings). The resource types those findings name did not change.
> - The shared messaging module *was* applied, to MiniStack only, from [`envs/local`](envs/local) (hashicorp/aws 6.75.0). See [local-ministack](../local-ministack/README.md).
>
> Treat the first real `apply` as a test: read the plan.

## What gets created

```text
                 alb_ingress_cidrs only
 internet ──▶ ALB (public subnets, :80 / :443) ──▶ ECS Fargate tasks (private subnets, :8080)
                                                     │  task role: sqs:SendMessage, s3:PutObject exports/*
                                                     ├──▶ RDS PostgreSQL 17 (private, encrypted, TLS forced)
                                                     ├──▶ SQS  <name>-events (+ DLQ, SSE)
                                                     ├──▶ S3   <name>-exports-* (private, SSE, versioned, TLS-only)
                                                     └──▶ CloudWatch Logs /ecs/<name>
 egress: one NAT gateway (ECR, SQS, Secrets Manager, Logs); S3 through a gateway endpoint
```

| File | Resources |
|---|---|
| `modules/aws_platform/network.tf` | VPC, 2 public and 2 private subnets in 2 AZs, IGW, one NAT gateway, S3 gateway endpoint, default SG emptied, VPC flow logs (rejects only) |
| `modules/aws_platform/security.tf` | Security groups: ALB ← `alb_ingress_cidrs`; tasks ← ALB only; RDS ← tasks only |
| `modules/aws_platform/database.tf` | RDS PostgreSQL: `publicly_accessible = false`, `storage_encrypted`, `rds.force_ssl = 1`, `idle_in_transaction_session_timeout = 60000` (so a session left idle in a transaction cannot stall log readers), master password managed in Secrets Manager (`manage_master_user_password`, never in state), 7-day backups, deletion protection on |
| `modules/messaging` | SQS queue + DLQ (SSE); S3 bucket (public access blocked, bucket-owner-enforced, SSE-S3, versioning, deny non-TLS). The local MiniStack env uses this module with the TLS-only policy off |
| `modules/aws_platform/iam.tf` | Execution role: pull this ECR repo, write this log group, read this one secret. Task role: send to this queue, put under `exports/` in this bucket. The only `*` is `ecr:GetAuthorizationToken`, which has no resource-level permissions |
| `modules/aws_platform/service.tf` | ECR (immutable tags, scan on push, keep 20), log group (30 days), ECS cluster (Container Insights), task definition (read-only root FS, uid 65532, container health check), ALB + target group (`/healthz`, so a database blip does not drain every task), service with circuit-breaker rollback |
| `terraform/outputs.tf` | `url`, `ecr_repository_url`, `events_queue_url`, `exports_bucket`, `db_endpoint`, `db_secret_arn`, `log_group` |

`terraform/` is a thin root: it configures the AWS provider and calls `modules/aws_platform`. It has no remote backend.

## Local (MiniStack)

`envs/local` calls the same messaging module with the provider pointed at MiniStack:

- `access_key` / `secret_key` = `test` (real AWS rejects this key)
- `skip_credentials_validation`, `skip_metadata_api_check`, `skip_requesting_account_id`
- `s3_use_path_style = true`
- every endpoint in the provider block set to `var.ministack_endpoint`
- endpoint validation: `http://localhost`, `127.0.0.1`, `ministack`, or `host.docker.internal` with a port. `amazonaws.com` is rejected

VPC, NAT, flow logs, RDS, ALB, ECS and Secrets Manager are not applied locally. Postgres stays a real database (`DATABASE_URL`). The TLS-only bucket policy is off because MiniStack is plain HTTP. Queue SSE, the dead-letter redrive policy, bucket versioning, SSE-S3, the public access block and ownership controls are on; they applied on MiniStack 1.5.46.

`examples/local-ministack/setup.sh` runs `terraform apply` in `envs/local`. Do not apply this directory with real AWS credentials. See [local-ministack](../local-ministack/README.md).

## Architecture

**ECS Fargate behind an ALB** is the reference deploy. The process is long-lived: Maud pages, gzip SSE live views, a Postgres event log, and a graceful shutdown. Lambda is a non-goal for this stack (timeouts, no durable inbound connection, cold starts). App Runner is a non-goal for the first stack (weaker control of idle timeout, draining, and the task role). A later worker-only Lambda would be a separate change.

## Environments and remote state

| Directory | State | Shape |
|---|---|---|
| `envs/local` | local file | MiniStack only. Safe to apply |
| `envs/dev` | `s3` key `dev/terraform.tfstate` | single-AZ RDS, one small task |
| `envs/prod` | `s3` key `prod/terraform.tfstate` | Multi-AZ RDS, two larger tasks, 90-day logs |
| `envs/bootstrap` | local file | state bucket + GitHub OIDC roles. Apply once, by hand |
| `terraform/` | local file | same module as dev, for `terraform validate`. Do not apply it as well as `envs/dev` |

`dev` and `prod` do not share state. Each `backend "s3"` block is empty; `backend.hcl.example` sets `bucket`, `key`, `region`, `encrypt` and `use_lockfile = true` (Terraform's S3 lock, Terraform >= 1.10). Copy it to `backend.hcl`, which is git-ignored. `terraform.tfvars` is git-ignored. No account id is committed.

The state bucket is private, versioned, SSE-S3, and denies non-TLS. `envs/bootstrap` creates it. Its own state stays on disk because the bucket does not exist yet. Nothing in this repository has created that bucket.

## GitHub Actions

[`.github/workflows/aws-plan.yml`](../../.github/workflows/aws-plan.yml) is `workflow_dispatch` only. It assumes `vars.AWS_PLAN_ROLE_ARN` with `id-token: write` and runs `terraform plan`. It does not apply, and it does not read `AWS_ACCESS_KEY_ID`. The role trusts `repo:justhamade/triad-rs:environment:aws-plan` only. Create that GitHub environment, set `AWS_PLAN_ROLE_ARN`, `TF_STATE_BUCKET`, `AWS_REGION`, `IMAGE_TAG` and `ALB_INGRESS_CIDR`, and do not store an access key.

`envs/bootstrap` also creates an apply role trusted by the environment `aws-apply`. The workflow does not assume it. Attaching a job that does is a later decision.

## Live connections

| Setting | Value | Why |
|---|---|---|
| ALB `idle_timeout` | 120 seconds | SSE comments every 15s. 120s covers a missed keep-alive. ALB allows 4000 |
| `enable_http2` | true | With `certificate_arn`, browsers negotiate HTTP/2. Port 80 stays HTTP/1.1, where a browser allows six connections per host ([web.md](../../docs/web.md)) |
| target `deregistration_delay` | 30 seconds | Datastar reconnects; the first event is the current view. A longer drain holds old tasks and their database connections |
| health check | `/healthz` | Liveness. `/readyz` would drop every task on a short database blip |

These values are in the module. They have not been measured against a real ALB.

## Migrations and secrets

App tasks still run migrations on boot. sqlx takes an advisory lock, so two tasks do not corrupt the schema. The RDS master password stays in Secrets Manager (`manage_master_user_password`) and is injected as `DATABASE_PASSWORD`. It is not in state, the image, or the task definition.

`bank-server migrate` connects, migrates, and exits. It refuses to run without `DATABASE_URL`. The task definition `${name}-migrate` uses that command and the master secret. Run it before a rollout when you want migrations to finish first:

```sh
aws ecs run-task --cluster "$(terraform output -raw cluster_name)" \
  --task-definition "$(terraform output -raw migrate_task_definition)" \
  --launch-type FARGATE \
  --network-configuration "awsvpcConfiguration={subnets=[$(terraform output -json private_subnet_ids | tr -d '[]\" ')],securityGroups=[$(terraform output -raw app_security_group_id)],assignPublicIp=DISABLED}"
```

[`sql/app_role.sql`](sql/app_role.sql) is the DML-only role to create once a database exists. Terraform does not run it. Tasks still connect as the master user until that role's secret replaces `DATABASE_PASSWORD`. `/readyz` does not notice a rotated password; restart the service after rotation (see the known limitations).

OpenTelemetry export is not in this stack. Command and projection spans already exist in process. A collector or CloudWatch EMF can be added later without becoming a required dependency.

## Deploy

**Do not run `terraform apply`, `docker push`, or `aws` against a real account unless Justin has said yes to that exact step.** `terraform fmt`, `init -backend=false` and `validate` need no credentials. `terraform plan` needs the account and should be read before any apply. This stack has never been applied.

Prerequisites, when that yes exists:

- An AWS account and credentials for an admin-capable role, used only in your own shell. GitHub uses OIDC, not long-lived keys.
- Terraform >= 1.10 (S3 lockfile).
- Docker with buildx.
- A state bucket from `envs/bootstrap`, and `backend.hcl` pointing at it.

```sh
cd examples/aws-deploy/envs/dev
cp terraform.tfvars.example terraform.tfvars   # alb_ingress_cidrs (required) and image_tag
cp backend.hcl.example backend.hcl             # bucket and region; key stays dev/terraform.tfstate
terraform init -backend-config=backend.hcl
terraform plan                                 # stop here until the plan is accepted

# 1. Create the ECR repository first (the service needs an image to start).
terraform apply -target=module.platform.aws_ecr_repository.app

# 2. Build and push the image (from the repository root). Tags are immutable: use a new tag per
#    release, and use the same value as image_tag in terraform.tfvars (required, no default).
TAG=v1   # must equal image_tag in terraform.tfvars
REPO=$(terraform output -raw ecr_repository_url)
aws ecr get-login-password | docker login --username AWS --password-stdin "${REPO%%/*}"
(cd ../../../.. && docker buildx build --platform linux/amd64 -f examples/docker/Dockerfile -t "$REPO:$TAG" --push .)

# 3. Everything else.
terraform apply
curl -s "$(terraform output -raw url)/healthz"
```

`envs/prod` is the same commands with its own `backend.hcl` key `prod/terraform.tfstate` and its own tfvars. Do not point both environments at one key.

Then follow [the bank-server README](../bank-server/README.md) with `$(terraform output -raw url)` as the base URL.

To release a new version: push a new tag, set `image_tag`, then `terraform apply`. ECS rolls the tasks and rolls back if they fail their health checks.

To read logs: `aws logs tail "$(terraform output -raw log_group)" --follow`.

## Cost (rough, not verified against current pricing)

These are ballpark **on-demand us-east-1** figures for the defaults. They are not quotes; check the [AWS Pricing Calculator](https://calculator.aws/) before relying on them.

| Item | Default | Roughly / month |
|---|---|---|
| NAT gateway | 1 | ~$33 + data processed |
| ALB | 1 | ~$16 + LCUs |
| Fargate | 1 task, 0.25 vCPU / 0.5 GB | ~$9 |
| RDS | db.t4g.micro, 20 GB gp3, single-AZ | ~$12 + ~$2.50 storage (Multi-AZ roughly doubles it) |
| Secrets Manager, SQS, S3, CloudWatch Logs, Container Insights | low volume | a few dollars |

Expect around **$75–90/month** idle with the defaults. The NAT gateway is the biggest fixed cost. To cut it, replace NAT with VPC interface endpoints (ECR api/dkr, SQS, Secrets Manager, Logs), but at ~$7/month each they only pay off at volume. For short tests, **destroy when done**.

## Teardown

```sh
# Unlock deletion protection, and allow Terraform to delete a versioned bucket and a non-empty
# ECR repo (otherwise destroy fails after `aws s3 rm`, which leaves object versions).
terraform apply -var db_deletion_protection=false -var allow_destroy_with_data=true

# allow_destroy_with_data turns on S3 force_destroy and ECR force_delete, which empty a
# versioned bucket and a non-empty registry. `aws s3 rm --recursive` is not enough on its
# own: it leaves object versions, and destroy would then fail.
terraform destroy -var db_deletion_protection=false -var allow_destroy_with_data=true
```

Keep `allow_destroy_with_data` false outside throwaway demos.

With the default `db_skip_final_snapshot = false`, RDS leaves a final snapshot called `<name>-final`. It costs storage until you delete it.

## Known limitations (read before production)

- **No authentication.** The API trusts the `x-actor` header. `alb_ingress_cidrs` has no default, so you must choose who can reach the API. Add auth (ALB + Cognito/OIDC, or in the app) before opening it to `0.0.0.0/0`.
- **HTTP unless `certificate_arn` is set.** With a certificate, port 80 redirects to HTTPS (TLS 1.3/1.2 policy).
- **The app connects as the RDS master user.** There is no separate least-privilege application role, so a compromised task has master-level database access. A production deploy should create a DML-only role on `triad_*`, run migrations with the master user (or a one-off task), and inject only the app role's secret. That split is not built.
- **Password rotation.** RDS rotates the managed secret (every 7 days by default). Running tasks keep the password they started with, so connections fail after a rotation until the tasks restart: `aws ecs update-service --cluster "$(terraform output -raw cluster_name)" --service "$(terraform output -raw service_name)" --force-new-deployment`. `/readyz` pings over a pooled, already-authenticated connection, so it does **not** detect a rotated password and the ALB may keep a broken task marked healthy. Make the restart part of the rotation runbook. Handling rotation in the app is planned, not built.
- Migrations run at every task start. sqlx takes a Postgres advisory lock, so concurrent starts are serialized.
- No autoscaling, WAF, or alarms. A single NAT gateway means a NAT outage in its AZ cuts egress for both AZs.
- SNS fan-out is not built. The outbox relay publishes to SQS only.

## Security scan: accepted findings

`trivy config .` (0.77.0) reports these, all deliberate:

| ID | Finding | Why accepted |
|---|---|---|
| AWS-0053 | ALB is public | It is the entry point. Access is limited by `alb_ingress_cidrs`, which has no default |
| AWS-0054 | HTTP listener | Only forwards when no certificate is given (demo). With `certificate_arn` it redirects to HTTPS |
| AWS-0104 | Task egress to 0.0.0.0/0 | Only port 443, to reach AWS APIs through NAT. Use interface endpoints to remove it |
| AWS-0132 | S3 uses SSE-S3, not a customer-managed KMS key | Simpler and cheaper. Switch to `aws:kms` with your own key if policy requires it |
| AWS-0176 | RDS IAM authentication off | The app authenticates with the Secrets Manager password |
