variable "github_repo" {
  description = "GitHub repository allowed to assume the roles, as owner/name."
  type        = string
  default     = "justhamade/triad-rs"

  validation {
    condition     = can(regex("^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$", var.github_repo))
    error_message = "github_repo must look like owner/name."
  }
}

variable "role_name_prefix" {
  description = "Prefix of the IAM roles this module creates, and of the ECS roles the apply role may pass."
  type        = string
  default     = "triad-bank"
}

variable "plan_environment" {
  description = "GitHub environment name whose OIDC subject may assume the plan role."
  type        = string
  default     = "aws-plan"
}

variable "state_bucket_name" {
  description = "Terraform state bucket the apply role may read and write. The same name as envs/bootstrap."
  type        = string
}

variable "apply_environment" {
  description = "GitHub environment name whose OIDC subject may assume the apply role. The plan workflow does not use this environment."
  type        = string
  default     = "aws-apply"
}
