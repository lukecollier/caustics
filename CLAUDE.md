# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Caustics is a single-threaded async webserver written in Rust for educational purposes. The project explores building a performant HTTP server using different async runtimes and I/O polling strategies.

**Key Goals:**
- Build a single-threaded webserver
- Experiment with async executors (primarily smol)
- Integrate with the stillwater library for high-level APIs
- Explore HTTP request parsing and response handling

## Architecture

The project has two main implementations:

### Main Server (`src/`)
- **src/main.rs**: Entry point that initializes the Server and LocalExecutor (smol-based)
- **src/server.rs**: Core server implementation with multiple strategies:
  - `smol_polling()`: Uses the `polling` crate with smol executor for low-level event handling
  - `tokio_poll()`: Alternative implementation using tokio runtime for comparison
  - HTTP request parsing using `httparse` crate
  - Connection state management via HashMap keyed by event IDs

### Experimental Implementation (`hyper_single/`)
- Reference implementation using the `hyper` HTTP framework with tokio
- Single-threaded setup using `tokio::main(flavor = "current_thread")`
- Useful as a comparison baseline for the main implementation

## Key Dependencies

- **smol** (2.0.2): Lightweight async executor used as primary runtime
- **polling** (3.11.0): Cross-platform I/O polling for event-driven architecture
- **tokio** (1.x): Alternative async runtime with metrics support
- **stillwater** (1.0.0): High-level API framework with Effect system
- **httparse** (1.10.1): HTTP request parser
- **tracing** (0.1.44): Async-aware logging/tracing

## Common Commands

### Building
```bash
cargo build              # Debug build
cargo build --release   # Optimized release build
```

### Running
```bash
cargo run              # Run the main server binary
cargo run --release    # Run with optimizations

# Run the hyper reference implementation
cargo run -p hyper_single
```

### Testing
The project currently lacks tests. To add and run tests:
```bash
cargo test             # Run all tests
cargo test --lib      # Run library tests only
cargo test -- --show-output  # Show println! output in tests
```

### Development
```bash
cargo check           # Quick compilation check without building
cargo clippy          # Lint warnings
cargo fmt             # Format code (nightly required)
```

### Server Interaction
Once running, connect to the server at `127.0.0.1:8080`:
```bash
nc 127.0.0.1 8080    # Connect and send HTTP requests
```

## Code Structure Notes

### Server Implementation Pattern
The Server struct manages routing and I/O polling. The `smol_polling()` method uses raw event-driven I/O:
- **Event key 0**: Represents the listener socket for accepting new connections
- **Event key N (N > 0)**: Represents individual connection sockets
- Connection buffers stored as `(buf: [u8; 8192], offset: usize, stream: TcpStream)` tuples

The `polling` crate provides unsafe APIs for registering/modifying socket events, requiring careful buffer lifecycle management.

### Async Runtime Integration
The codebase explores different async patterns:
- `smol` executor with explicit `yield_now()` for yielding control
- `tokio` runtime as a comparison approach
- Future integration with stillwater's Effect system (currently partially implemented with commented code)

### HTTP Parsing
Uses `httparse` for zero-copy HTTP request parsing. The parser returns `httparse::Status` indicating whether a request is `Complete` or `Partial`, handling streaming input appropriately.

## Important Notes

- The Edition in Cargo.toml is set to `2024` (note: this is experimental, not the standard 2021 edition)
- The project is early-stage with extensive TODO comments and experimental code sections
- Some implementations are commented out (stillwater Effect integration), indicating ongoing design decisions
- Buffer safety is critical when using the `polling` crate's unsafe APIs
- The README contains pseudo-code examples showing intended API usage that doesn't yet exist in the codebase
