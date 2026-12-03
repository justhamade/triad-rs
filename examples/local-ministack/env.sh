# shellcheck shell=bash
# Source this file: `. examples/local-ministack/env.sh`
# Ministack accepts any credentials; these are dummies, never real keys.
export AWS_ENDPOINT_URL="${AWS_ENDPOINT_URL:-http://localhost:4566}"
export AWS_REGION="${AWS_REGION:-us-east-1}"
export AWS_DEFAULT_REGION="$AWS_REGION"
export AWS_ACCESS_KEY_ID="${AWS_ACCESS_KEY_ID:-test}"
export AWS_SECRET_ACCESS_KEY="${AWS_SECRET_ACCESS_KEY:-test}"
export TRIAD_S3_FORCE_PATH_STYLE=true
export TRIAD_EXPORT_BUCKET="${TRIAD_EXPORT_BUCKET:-triad-exports}"
export TRIAD_EVENTS_QUEUE_NAME="${TRIAD_EVENTS_QUEUE_NAME:-triad-events}"
export TRIAD_EVENTS_QUEUE_URL="${TRIAD_EVENTS_QUEUE_URL:-$AWS_ENDPOINT_URL/000000000000/$TRIAD_EVENTS_QUEUE_NAME}"

# Always pass the endpoint explicitly: AWS CLI v1 ignores AWS_ENDPOINT_URL for some services
# (SQS), and would otherwise send requests to real AWS.
awsl() { aws --endpoint-url "$AWS_ENDPOINT_URL" "$@"; }
