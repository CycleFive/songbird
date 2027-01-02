# About this fork

This is [songbird](https://github.com/serenity-rs/songbird) as [cracktunes](https://github.com/cycle-five/cracktunes) uses it. Cracktunes builds from the branch **`pure-rust-opus`**. Our changes are no longer offered upstream: songbird does not accept AI-written work, and much of this is.

## What is different

`pure-rust-opus` is songbird's `current` branch, plus what its `serenity-next` branch adds to build against serenity `next`, plus:

| Change | Since |
|---|---|
| The Opus codec is [`opus-pure`](https://crates.io/crates/opus-pure), written in Rust. There is no C codec and no option for one. | 2026-12-31 |
| HLS streams of fragmented MP4 play: the section their playlist's `EXT-X-MAP` names is fetched first. SoundCloud's AAC streams need it. | 2027-01-01 |
| Received audio in encrypted (DAVE) calls decodes properly. By iircle, from upstream pull request 322, which was still open when it was merged here. | 2027-01-01 |
| On `symphonia-0.6` only: encrypted (DAVE) calls use davey 0.4, with its security fixes. When someone joins or leaves, we send with the new key once Discord says that everyone has it, not at once. | 2027-01-02 |
| On `symphonia-0.6` only: seeking forward in a WebM stream over HTTP works, as it did with symphonia 0.5. Version 0.6.1 jumps there even when the source can only be read forwards, which ended every YouTube song that was seeked. | 2027-01-01 |
| A seek made while a track is still loading is kept until it is ready. | 2026-12-28 |
| YouTube streams are not fetched before yt-dlp's `available_at`, waiting up to 45 seconds. Offered upstream as pull request 317 and closed under the AI rule. | 2026-10-27 |
| A `YoutubeDl` input looks its video up once, not twice, and its debug output leaves the stream URL out. | 2026-10-27 |

## Keeping up with upstream

1. Sync `current` on GitHub. It is an exact copy of upstream's, so keep our changes out of it.
2. Merge `current` into `pure-rust-opus`.

Syncing `current` never brings changes for serenity `next`. Those are in upstream's `serenity-next` branch.

## Branches

**Don't delete a branch that something was built from.** Lock files name the branch as well as the commit, so older versions may no longer build without it.

### In use

| Branch | What it is |
|---|---|
| `pure-rust-opus` | The working branch. Cracktunes v0.66.0 and later. |
| `current` | Copy of upstream's main branch. |
| `symphonia-0.6` | `pure-rust-opus` plus what upstream's `serenity-next` gained in October 2026: symphonia 0.6, reqwest 0.13 and newer versions of most other dependencies. For cracktunes v0.67.0; `pure-rust-opus` takes it over once it has proved itself. |
| `bot-template-experiment` | One commit from May 2026 on top of `serenity-next`: reqwest 0.13, so that [bot-template-rs](https://github.com/cycle-five/bot-template-rs) has one version of reqwest and not two. Cracktunes never used it, but bot-template-rs still builds from it. Upstream's `serenity-next` made the same move in October 2026, so bot-template-rs could probably switch to that. |

### No longer used

| Branch | What it was for | Why it stopped |
|---|---|---|
| `my-next` | November 2023. Adds a YouTube search to `YoutubeDl` that returns the results instead of playing the first, on top of the `next` branch of the time. Cracktunes v0.2.14. | The search was rewritten and accepted upstream in December 2023 (pull request 210). Cracktunes v0.2.15 went back to upstream, and songbird still has it. |
| `next` | Copy of upstream's. In late 2023 it carried the first versions of that search, for cracktunes v0.2.12. Those commits are no longer on any branch. | As above. Upstream's `next` has barely moved since April 2026. |
| `serenity-next` | Copy of upstream's. From December 2024 it had one commit of its own, which pointed it at our serenity fork. | By August 2026 it matched upstream exactly, so cracktunes used upstream's directly. |
| `serenity-next-cracktunes` | October to December 2026. `serenity-next` plus the `available_at`, single lookup and seek changes above. Cracktunes v0.45.2 to v0.65.0. | `pure-rust-opus` continues from its last commit and contains all of it. |
| `ytdl-available-at` | October 2026. The `available_at` change alone, based on `current`, for pull request 317. | The pull request was closed. `pure-rust-opus` has the change. |
| `fix/dave-receive-length` | December 2026. Our own fix for received DAVE audio. | Replaced by iircle's, which does more. |
| `gh-pages` | Documentation that upstream's automation published here until February 2025. | Nothing uses it. |

### The other fork

[cycle-five/songbird](https://github.com/cycle-five/songbird), on the personal account, is older (May 2023).

| Branch | What it was for |
|---|---|
| `current` | Newer dependencies, mainly reqwest 0.12, before upstream had them. Cracktunes v0.3.5 to v0.3.10, April to August 2024. An exact copy of upstream's again since. |
| `current-2024-07-09`, `current-2024-07-09-2` | Backups of that `current`, by their names and dates from the day it was redone. |
| `ytdl-search` | The branch behind pull request 210, December 2023. Merged upstream. |
| `next1` | An attempt at voice receive in May 2023 and at moving to `next` in October 2023. Its last commit is called "aborted port to next". |

## What cracktunes was built with

| Cracktunes | Dates | Songbird |
|---|---|---|
| to v0.2.11 | to November 2023 | upstream: releases, then `current` |
| v0.2.12 | November 2023 | this fork, `next` |
| v0.2.14 | December 2023 | this fork, `my-next` |
| v0.2.15 to v0.3.4 | December 2023 to April 2024 | upstream `current` |
| v0.3.5 to v0.3.10 | April to August 2024 | the personal fork, `current` |
| v0.3.11 to v0.3.15-alpha.2 | August to November 2024 | upstream `current` |
| v0.3.16-alpha.2 | November 2024 | upstream `serenity-next` |
| v0.3.15-alpha.3 and v0.3.16-alpha.3 | December 2024 on | this fork, `serenity-next` |
| v0.4.0 to v0.45.1 | August to October 2026 | upstream `serenity-next` |
| v0.45.2 to v0.65.0 | October to December 2026 | this fork, `serenity-next-cracktunes` |
| v0.66.0 | since December 2026 | this fork, `pure-rust-opus` |
