// src/render.rs
use std::time::Instant;

use rand::seq::SliceRandom;
use tera::{Context, Tera};

use crate::error::AppError;

const GEN_PHRASES: &[&str] = &[
    "gotten up, washed its face and dressed up",
    "grown up, gotten a family and became old",
    "gotten tired of watching tv and went outside",
    "conquered Poland",
    "stole a pack of cigs from a middle schooler",
    "broken mom's favorite vase",
    "gotten into a bar fight",
    "accidentally deleted the homework",
    "walked the dog",
    "fed the cat",
    "destroyed the evidence",
    "lost all the money in a poker game",
    "gotten scolded by its dad",
    "found the meaning of life",
    "tripped and broken a leg",
    "eaten cold microwave dinner",
    "gotten lost in the library",
    "invested in bitcoin",
    "lost the bitcoin wallet",
    "flipped a table",
    "pushed over a chair",
    "complained to the admin",
    "simply loaded",
    "forgot to put the uranium into a lead container",
    "passed the JavaScript exam",
    "pondered deep thoughts with Confucious",
    "started the Third World War",
    "summoned an electrician with a wire pentagram",
    "pissed off the sysadmins",
    "broaded the ozone hole",
    "used iTunes to build weapons",
    "burnt out creatively",
    "gotten left speechless",
    "annihilated PHP",
    "opened a portal to another dimension",
    "hacked Yahoo!",
    "bought a WinRar license",
    "downloaded the internet",
    "installed Windows on a MacBook",
    "encrypted the drive with a key",
    "littered around",
    "acquired Apple for 9 billion dollars",
    "shot a nuke at the sun",
    "established communications with the aliens",
    "added itself to Wikipedia",
    "gotten expelled from college",
    "invented USB Type-D",
    "archived the moon",
    "failed to come up with anything",
    "come up with a new esoteric programming language",
    "stolen a patent",
    "released Half-Life 3",
    "printed a 4D printer",
    "bought a Galaxy Note 7",
    "gotten blown up by a Galaxy Note 7",
    "failed a psychological exam",
    "taken a picture of the code and given it to the browser",
];

pub fn render(
    tera: &Tera,
    template: &str,
    ctx: &mut Context,
    start: Instant,
    unread_notifications: Option<i64>,
) -> Result<String, AppError> {
    let elapsed = start.elapsed().as_secs_f64();
    let phrase = GEN_PHRASES
        .choose(&mut rand::thread_rng())
        .unwrap_or(&"generated");

    ctx.insert("gen_phrase", phrase);
    ctx.insert("gen_time_secs", &format!("{:.4}", elapsed));
    ctx.insert("unread_notifications", &unread_notifications.unwrap_or(0));

    Ok(tera.render(template, ctx)?)
}
