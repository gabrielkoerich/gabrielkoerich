# Encore vs Terraform

One Encore.ts service that declares a Postgres database, a Pub/Sub topic, a subscription and a cron job in code, next to the Terraform that provisions the same four things on AWS.

Every tool runs in a container. Nothing is installed on the host except Docker and `just`.

| Recipe | What it does |
|---|---|
| `just build` | Builds an image with the Encore CLI (pinned to 1.58.6), then runs `encore build docker` inside it |
| `just up` | Starts Postgres and NSQ, applies the migration, starts the app on port 4100 |
| `just signup` | Posts a signup and prints the row the subscriber marked as welcomed |
| `just validate` | Runs `terraform fmt`, `init` and `validate` on `terraform/main.tf` in the official image |
| `just down` | Stops everything and drops the volumes |
| `just clean` | Runs `down`, then removes the cached volumes and the two images |

## Layout

- `app/signups/signups.ts`: the service, 38 lines, four infrastructure declarations
- `app/infra.config.json`: what a self-hosted build needs to know about the Postgres and NSQ it runs against
- `terraform/main.tf`: 14 AWS resources for the same database, topic, subscription and schedule
- `compose.yaml`: Postgres, NSQ and the built image

The image does not apply migrations when it starts, so `just up` applies `app/signups/migrations/1_create_signups.up.sql` with `psql` first.
