// src/db/notifications.rs
use sqlx::SqlitePool;

use crate::models::notification::{EventType, NotificationActor, NotificationBucket};

pub async fn notify_thread_reply(
    pool: &SqlitePool,
    thread_id: i64,
    thread_author_id: &str,
    actor_id: &str,
    reply_post_id: i64,
) -> sqlx::Result<()> {
    if thread_author_id == actor_id {
        return Ok(());
    }

    let bucket_id: i64 = upsert_bucket(
        pool,
        thread_author_id,
        EventType::ThreadReply,
        thread_id,
    )
    .await?;

    upsert_actor(pool, bucket_id, actor_id, reply_post_id, false).await?;
    Ok(())
}

pub async fn notify_quote_mention(
    pool: &SqlitePool,
    thread_id: i64,
    quoted_author_id: &str,
    actor_id: &str,
    reply_post_id: i64,
) -> sqlx::Result<()> {
    if quoted_author_id == actor_id {
        return Ok(());
    }

    let bucket_id: i64 = upsert_bucket(
        pool,
        quoted_author_id,
        EventType::QuoteMention,
        thread_id,
    )
    .await?;

    upsert_actor(pool, bucket_id, actor_id, reply_post_id, true).await?;

    // If this same actor had a plain thread_reply entry for this thread, remove
    // it, the more specific quote_mention supersedes it for this recipient
    sqlx::query(
        "DELETE FROM notification_actors
         WHERE actor_id = ?
           AND bucket_id = (
               SELECT id FROM notification_buckets
               WHERE recipient_id = ?
                 AND event_type = 'thread_reply'
                 AND thread_id = ?
           )",
    )
    .bind(actor_id)
    .bind(quoted_author_id)
    .bind(thread_id)
    .execute(pool)
    .await?;

    // Clean up now-empty thread_reply buckets
    sqlx::query(
        "DELETE FROM notification_buckets
         WHERE event_type = 'thread_reply'
           AND recipient_id = ?
           AND thread_id = ?
           AND NOT EXISTS (
               SELECT 1 FROM notification_actors WHERE bucket_id = notification_buckets.id
           )",
    )
    .bind(quoted_author_id)
    .bind(thread_id)
    .execute(pool)
    .await?;

    Ok(())
}

async fn upsert_bucket(
    pool: &SqlitePool,
    recipient_id: &str,
    event_type: EventType,
    thread_id: i64,
) -> sqlx::Result<i64> {
    let event_str = event_type_to_str(&event_type);

    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO notification_buckets (recipient_id, event_type, thread_id)
         VALUES (?, ?, ?)
         ON CONFLICT (recipient_id, event_type, thread_id) DO UPDATE
             SET updated_at = datetime('now'),
                 read_at    = NULL
         RETURNING id",
    )
    .bind(recipient_id)
    .bind(event_str)
    .bind(thread_id)
    .fetch_one(pool)
    .await?;

    Ok(id)
}

// when `is_upgrade` is true (quote superseding plain reply) we always overwrite
// the actor's post_id so the link points to the most relevant post
async fn upsert_actor(
    pool: &SqlitePool,
    bucket_id: i64,
    actor_id: &str,
    post_id: i64,
    is_upgrade: bool,
) -> sqlx::Result<()> {
    if is_upgrade {
        sqlx::query(
            "INSERT INTO notification_actors (bucket_id, actor_id, post_id)
             VALUES (?, ?, ?)
             ON CONFLICT (bucket_id, actor_id) DO UPDATE
                 SET post_id    = excluded.post_id,
                     created_at = datetime('now')",
        )
        .bind(bucket_id)
        .bind(actor_id)
        .bind(post_id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO notification_actors (bucket_id, actor_id, post_id)
             VALUES (?, ?, ?)
             ON CONFLICT (bucket_id, actor_id) DO NOTHING",
        )
        .bind(bucket_id)
        .bind(actor_id)
        .bind(post_id)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn list_for_user(
    pool: &SqlitePool,
    recipient_id: &str,
) -> sqlx::Result<Vec<NotificationBucket>> {
    #[derive(sqlx::FromRow)]
    struct BucketRow {
        id: i64,
        event_type: String,
        thread_id: i64,
        thread_title: String,
        category_slug: String,
        read_at: Option<String>,
        created_at: String,
        updated_at: String,
    }

    let buckets: Vec<BucketRow> = sqlx::query_as(
        "SELECT
            nb.id,
            nb.event_type,
            nb.thread_id,
            COALESCE(p.title, '[untitled]') AS thread_title,
            c.slug                          AS category_slug,
            nb.read_at,
            nb.created_at,
            nb.updated_at
         FROM notification_buckets nb
         JOIN posts p ON p.id = nb.thread_id
         JOIN categories c ON c.id = p.category_id
         WHERE nb.recipient_id = ?
         ORDER BY nb.updated_at DESC",
    )
    .bind(recipient_id)
    .fetch_all(pool)
    .await?;

    if buckets.is_empty() {
        return Ok(vec![]);
    }

    let bucket_ids: Vec<i64> = buckets.iter().map(|b| b.id).collect();

    #[derive(sqlx::FromRow)]
    struct ActorRow {
        bucket_id: i64,
        actor_id: String,
        actor_username: String,
        actor_color: Option<String>,
        post_id: i64,
    }

    let placeholders = bucket_ids
        .iter()
        .map(|_| "?")
        .collect::<Vec<_>>()
        .join(", ");
    let query = format!(
        "SELECT
            na.bucket_id,
            na.actor_id,
            u.username  AS actor_username,
            u.color     AS actor_color,
            na.post_id
         FROM notification_actors na
         JOIN users u ON u.id = na.actor_id
         WHERE na.bucket_id IN ({})
         ORDER BY na.created_at ASC",
        placeholders
    );

    let mut q = sqlx::query_as::<_, ActorRow>(&query);
    for id in &bucket_ids {
        q = q.bind(*id);
    }
    let actor_rows = q.fetch_all(pool).await?;

    let mut out = Vec::with_capacity(buckets.len());
    for b in buckets {
        let actors = actor_rows
            .iter()
            .filter(|a| a.bucket_id == b.id)
            .map(|a| NotificationActor {
                actor_id: a.actor_id.clone(),
                actor_username: a.actor_username.clone(),
                actor_color: a.actor_color.clone(),
                post_id: a.post_id,
            })
            .collect();

        out.push(NotificationBucket {
            id: b.id,
            event_type: str_to_event_type(&b.event_type),
            thread_id: b.thread_id,
            thread_title: b.thread_title,
            category_slug: b.category_slug,
            read_at: b.read_at,
            created_at: b.created_at,
            updated_at: b.updated_at,
            actors,
        });
    }

    Ok(out)
}

pub async fn count_unread(pool: &SqlitePool, recipient_id: &str) -> sqlx::Result<i64> {
    let (count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notification_buckets
         WHERE recipient_id = ? AND read_at IS NULL",
    )
    .bind(recipient_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

pub async fn mark_all_read(pool: &SqlitePool, recipient_id: &str) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notification_buckets
         SET read_at = datetime('now')
         WHERE recipient_id = ? AND read_at IS NULL",
    )
    .bind(recipient_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_one_read(pool: &SqlitePool, bucket_id: i64, recipient_id: &str) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notification_buckets
         SET read_at = datetime('now')
         WHERE id = ? AND recipient_id = ? AND read_at IS NULL",
    )
    .bind(bucket_id)
    .bind(recipient_id)
    .execute(pool)
    .await?;
    Ok(())
}

fn event_type_to_str(e: &EventType) -> &'static str {
    match e {
        EventType::ThreadReply => "thread_reply",
        EventType::QuoteMention => "quote_mention",
    }
}

fn str_to_event_type(s: &str) -> EventType {
    match s {
        "quote_mention" => EventType::QuoteMention,
        _ => EventType::ThreadReply,
    }
}
