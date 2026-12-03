output "url" {
  description = "Service URL (HTTP unless certificate_arn is set; point your DNS at alb_dns_name for HTTPS)."
  value       = "${var.certificate_arn == "" ? "http" : "https"}://${aws_lb.this.dns_name}"
}

output "alb_dns_name" {
  description = "Load balancer DNS name."
  value       = aws_lb.this.dns_name
}

output "ecr_repository_url" {
  description = "Push the bank-server image here."
  value       = aws_ecr_repository.app.repository_url
}

output "events_queue_url" {
  description = "SQS queue the outbox relay publishes to."
  value       = aws_sqs_queue.events.url
}

output "exports_bucket" {
  description = "S3 bucket for POST /accounts/{id}/export."
  value       = aws_s3_bucket.exports.bucket
}

output "db_endpoint" {
  description = "RDS endpoint (private; reachable only from the tasks' security group)."
  value       = aws_db_instance.this.address
}

output "db_secret_arn" {
  description = "Secrets Manager secret holding the RDS master credentials (managed and rotated by RDS)."
  value       = aws_db_instance.this.master_user_secret[0].secret_arn
}

output "log_group" {
  description = "CloudWatch Logs group with the service's JSON logs."
  value       = aws_cloudwatch_log_group.app.name
}
