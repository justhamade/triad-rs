data "aws_caller_identity" "current" {}
data "aws_partition" "current" {}

data "tls_certificate" "github" {
  url = "https://token.actions.githubusercontent.com"
}

resource "aws_iam_openid_connect_provider" "github" {
  url            = "https://token.actions.githubusercontent.com"
  client_id_list = ["sts.amazonaws.com"]
  # AWS no longer checks this thumbprint for GitHub; the API still requires one.
  # Reading it from the live certificate avoids a stale hardcoded value.
  thumbprint_list = [data.tls_certificate.github.certificates[0].sha1_fingerprint]
}

data "aws_iam_policy_document" "github_plan" {
  statement {
    actions = ["sts:AssumeRoleWithWebIdentity"]
    principals {
      type        = "Federated"
      identifiers = [aws_iam_openid_connect_provider.github.arn]
    }
    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:aud"
      values   = ["sts.amazonaws.com"]
    }
    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:sub"
      values   = ["repo:${var.github_repo}:environment:${var.plan_environment}"]
    }
  }
}

data "aws_iam_policy_document" "github_apply" {
  statement {
    actions = ["sts:AssumeRoleWithWebIdentity"]
    principals {
      type        = "Federated"
      identifiers = [aws_iam_openid_connect_provider.github.arn]
    }
    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:aud"
      values   = ["sts.amazonaws.com"]
    }
    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:sub"
      values   = ["repo:${var.github_repo}:environment:${var.apply_environment}"]
    }
  }
}

resource "aws_iam_role" "plan" {
  name               = "${var.role_name_prefix}-gha-plan"
  description        = "GitHub Actions plan for ${var.github_repo}. Read-only. Cannot create resources."
  assume_role_policy = data.aws_iam_policy_document.github_plan.json
}

resource "aws_iam_role_policy_attachment" "plan_read" {
  role       = aws_iam_role.plan.name
  policy_arn = "arn:${data.aws_partition.current.partition}:iam::aws:policy/ReadOnlyAccess"
}

# Not assumed by .github/workflows/aws-plan.yml. It exists so a later, explicit
# apply job can use a role that is not AdministratorAccess. Review it before
# anyone adds that job.
resource "aws_iam_role" "apply" {
  name               = "${var.role_name_prefix}-gha-apply"
  description        = "GitHub Actions apply for ${var.github_repo}. Not used by the plan workflow."
  assume_role_policy = data.aws_iam_policy_document.github_apply.json
}

data "aws_iam_policy_document" "apply" {
  statement {
    sid = "TerraformState"
    actions = [
      "s3:ListBucket",
      "s3:GetObject",
      "s3:PutObject",
      "s3:DeleteObject",
    ]
    resources = [
      "arn:${data.aws_partition.current.partition}:s3:::${var.state_bucket_name}",
      "arn:${data.aws_partition.current.partition}:s3:::${var.state_bucket_name}/*",
    ]
  }

  statement {
    sid = "NetworkDatabaseCompute"
    actions = [
      "ec2:*",
      "elasticloadbalancing:*",
      "ecs:*",
      "ecr:*",
      "rds:*",
      "logs:*",
      "cloudwatch:*",
      "sqs:*",
      "secretsmanager:*",
      "kms:DescribeKey",
      "kms:CreateGrant",
      "kms:ListGrants",
      "kms:RevokeGrant",
    ]
    resources = ["*"]
  }

  statement {
    sid = "ExportBucket"
    actions = [
      "s3:*",
    ]
    resources = [
      "arn:${data.aws_partition.current.partition}:s3:::${var.role_name_prefix}-*",
      "arn:${data.aws_partition.current.partition}:s3:::${var.role_name_prefix}-*/*",
    ]
  }

  statement {
    sid = "RolesThisStackCreates"
    actions = [
      "iam:CreateRole",
      "iam:DeleteRole",
      "iam:GetRole",
      "iam:UpdateRole",
      "iam:UpdateAssumeRolePolicy",
      "iam:TagRole",
      "iam:UntagRole",
      "iam:ListRolePolicies",
      "iam:ListAttachedRolePolicies",
      "iam:ListInstanceProfilesForRole",
      "iam:PutRolePolicy",
      "iam:GetRolePolicy",
      "iam:DeleteRolePolicy",
      "iam:AttachRolePolicy",
      "iam:DetachRolePolicy",
      "iam:PassRole",
    ]
    resources = [
      "arn:${data.aws_partition.current.partition}:iam::${data.aws_caller_identity.current.account_id}:role/${var.role_name_prefix}-*",
    ]
  }
}

resource "aws_iam_role_policy" "apply" {
  name   = "apply-stack"
  role   = aws_iam_role.apply.id
  policy = data.aws_iam_policy_document.apply.json
}
