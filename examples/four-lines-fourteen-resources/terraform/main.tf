terraform {
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.0"
    }
  }
}

provider "aws" {
  region = var.region
}

variable "region" {
  type    = string
  default = "us-east-1"
}

variable "vpc_id" {
  type = string
}

variable "private_subnet_ids" {
  type = list(string)
}

variable "app_security_group_id" {
  type = string
}

variable "digest_url" {
  type        = string
  description = "Public URL of the digest endpoint the schedule calls"
}

# new SQLDatabase("signups", { migrations: "./migrations" })
resource "aws_db_subnet_group" "signups" {
  name       = "signups"
  subnet_ids = var.private_subnet_ids
}

resource "aws_security_group" "signups_db" {
  name   = "signups-db"
  vpc_id = var.vpc_id

  ingress {
    from_port       = 5432
    to_port         = 5432
    protocol        = "tcp"
    security_groups = [var.app_security_group_id]
  }
}

resource "aws_db_instance" "signups" {
  identifier                  = "signups"
  engine                      = "postgres"
  engine_version              = "17"
  instance_class              = "db.t4g.micro"
  allocated_storage           = 20
  db_name                     = "signups"
  username                    = "encore"
  manage_master_user_password = true
  db_subnet_group_name        = aws_db_subnet_group.signups.name
  vpc_security_group_ids      = [aws_security_group.signups_db.id]
  skip_final_snapshot         = true
}

# new Topic<SignupEvent>("signed-up", { deliveryGuarantee: "at-least-once" })
resource "aws_sns_topic" "signed_up" {
  name = "signed-up"
}

# new Subscription(signedUp, "send-welcome", { handler })
resource "aws_sqs_queue" "send_welcome_dlq" {
  name                      = "send-welcome-dlq"
  message_retention_seconds = 604800
}

resource "aws_sqs_queue" "send_welcome" {
  name                       = "send-welcome"
  visibility_timeout_seconds = 30
  message_retention_seconds  = 604800

  redrive_policy = jsonencode({
    deadLetterTargetArn = aws_sqs_queue.send_welcome_dlq.arn
    maxReceiveCount     = 100
  })
}

resource "aws_sqs_queue_policy" "send_welcome" {
  queue_url = aws_sqs_queue.send_welcome.id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Principal = { Service = "sns.amazonaws.com" }
      Action    = "sqs:SendMessage"
      Resource  = aws_sqs_queue.send_welcome.arn
      Condition = { ArnEquals = { "aws:SourceArn" = aws_sns_topic.signed_up.arn } }
    }]
  })
}

resource "aws_sns_topic_subscription" "send_welcome" {
  topic_arn            = aws_sns_topic.signed_up.arn
  protocol             = "sqs"
  endpoint             = aws_sqs_queue.send_welcome.arn
  raw_message_delivery = true
}

# new CronJob("daily-digest", { schedule: "0 9 * * *", endpoint: digest })
resource "aws_cloudwatch_event_connection" "digest" {
  name               = "digest"
  authorization_type = "API_KEY"

  auth_parameters {
    api_key {
      key   = "x-cron"
      value = "replace-me"
    }
  }
}

resource "aws_cloudwatch_event_api_destination" "digest" {
  name                = "digest"
  invocation_endpoint = var.digest_url
  http_method         = "POST"
  connection_arn      = aws_cloudwatch_event_connection.digest.arn
}

resource "aws_iam_role" "scheduler" {
  name = "daily-digest-scheduler"

  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Principal = { Service = "events.amazonaws.com" }
      Action    = "sts:AssumeRole"
    }]
  })
}

resource "aws_iam_role_policy" "scheduler" {
  role = aws_iam_role.scheduler.id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect   = "Allow"
      Action   = "events:InvokeApiDestination"
      Resource = aws_cloudwatch_event_api_destination.digest.arn
    }]
  })
}

resource "aws_cloudwatch_event_rule" "daily_digest" {
  name                = "daily-digest"
  schedule_expression = "cron(0 9 * * ? *)"
}

resource "aws_cloudwatch_event_target" "daily_digest" {
  rule     = aws_cloudwatch_event_rule.daily_digest.name
  arn      = aws_cloudwatch_event_api_destination.digest.arn
  role_arn = aws_iam_role.scheduler.arn
}

output "database_endpoint" {
  value = aws_db_instance.signups.endpoint
}

output "signed_up_topic_arn" {
  value = aws_sns_topic.signed_up.arn
}

output "send_welcome_queue_url" {
  value = aws_sqs_queue.send_welcome.id
}
