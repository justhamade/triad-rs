output "plan_role_arn" {
  description = "Role ARN for the plan workflow. Set it as the GitHub variable AWS_PLAN_ROLE_ARN. It is not a secret."
  value       = aws_iam_role.plan.arn
}

output "apply_role_arn" {
  description = "Role ARN that could apply the stack. The workflow in this repo does not assume it."
  value       = aws_iam_role.apply.arn
}

output "oidc_provider_arn" {
  description = "GitHub OIDC provider ARN."
  value       = aws_iam_openid_connect_provider.github.arn
}
