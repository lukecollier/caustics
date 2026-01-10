# Caustics

_Additionally, the term can describe substances that are capable of burning or corroding organic tissue by chemical action._

## Goals
- Single threaded webserver for fun and a lack of profit
- Maybe a custom executor but honestly smol is probably the best bet
- Using stillwater to provide high level API's


```rust

use caustics::Server;
use stillwater::prelude::*;
use anyhow::Error;

fn fetch_todo(id: String) -> impl Effect<Output = Todo, Error = anyhow::Error, Env = AppEnv> {
     from_fn(move |env: &AppEnv| env.db.fetch_todo(id))
}

fn fetch_user(id: String) -> impl Effect<Output = User, Error = anyhow::Er<LeftMouse>ror, Env = AppEnv> {
     from_fn(move |env: &AppEnv| env.db.fetch_todo(id))
}

fn put_users(id: ) -> impl Effect<Output = User, Error = anyhow::Error, Env = AppEnv> {
     from_fn(move |env: &AppEnv| env.db.fetch_todo(id))
}

// server.rs
fn get<T: serde::Serialize>(path: Path)

fn main() {
    
    let server = Server::builder()
        .middlewate(async |request| request)
        .get::<Json>(path!("todos" / String), fetch_todos())
        .get::<Json>(path!("users" / String), fetch_users())
        // ould we potentially use generics to signify the Mime type?!?!?
        .post::<Json, Json>(path!("users" / User), fetch_users())
        .with_env(AppEnv::live());
    smol::block_on(server.start());
}

```
