import { api } from "encore.dev/api";
import { CronJob } from "encore.dev/cron";
import { Subscription, Topic } from "encore.dev/pubsub";
import { SQLDatabase } from "encore.dev/storage/sqldb";

const db = new SQLDatabase("signups", { migrations: "./migrations" });

interface SignupEvent {
    email: string;
}

export const signedUp = new Topic<SignupEvent>("signed-up", {
    deliveryGuarantee: "at-least-once",
});

export const signup = api(
    { expose: true, method: "POST", path: "/signup" },
    async ({ email }: { email: string }): Promise<{ id: number }> => {
        const row = await db.queryRow<{ id: number }>`
            INSERT INTO signups (email) VALUES (${email}) RETURNING id
        `;
        await signedUp.publish({ email });
        return { id: row!.id };
    },
);

new Subscription(signedUp, "send-welcome", {
    handler: async ({ email }) => {
        await db.exec`UPDATE signups SET welcomed = true WHERE email = ${email}`;
    },
});

export const digest = api({}, async (): Promise<{ total: number }> => {
    const row = await db.queryRow<{ total: number }>`SELECT count(*)::int AS total FROM signups`;
    return { total: row!.total };
});

new CronJob("daily-digest", { title: "Count signups", schedule: "0 9 * * *", endpoint: digest });
