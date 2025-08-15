# CLAUDE.md

## Tauri Backend Source Directory

This directory contains the complete Rust backend for Claude Suite, built with Tauri 2.x.

## Directory Structure

### Core Application
- **main.rs**: Application entry point and Tauri setup
- **lib.rs**: Library exports and module declarations
- **i18n.rs**: Internationalization utilities for Rust

### Commands (`commands/`)
- **claude.rs**: Core Claude CLI integration and process management
- **agents.rs**: Agent execution and GitHub integration
- **mcp.rs**: MCP server lifecycle and configuration
- **storage.rs**: SQLite database operations
- **provider.rs**: Provider configuration management
- **proxy.rs**: Complete proxy service management
- **clipboard.rs**: Clipboard image handling
- **slash_commands.rs**: Custom slash command system
- **usage.rs**: Usage statistics tracking
- **about.rs**: Application information and version
- **relay_adapters/**: Relay station adapter implementations
- **relay_stations.rs**: Relay station management logic

### Proxy System (`proxy/`)
- **server.rs**: HTTP proxy server implementation
- **client.rs**: HTTP client with proxy support
- **config.rs**: Proxy configuration management
- **types.rs**: Proxy-related data structures
- **endpoint_manager.rs**: Endpoint failover and load balancing
- **request_handler.rs**: Request processing and forwarding
- **stats_collector.rs**: Real-time statistics collection
- **logger.rs**: Request logging and token tracking
- **database.rs**: Proxy-specific database operations
- **utils.rs**: Proxy utility functions
- **constants.rs**: Proxy system constants

### Checkpoint System (`checkpoint/`)
- **manager.rs**: Session checkpoint management
- **state.rs**: Checkpoint state persistence
- **storage.rs**: Checkpoint data storage
- **mod.rs**: Module exports

### Process Management (`process/`)
- **registry.rs**: Process lifecycle management
- **mod.rs**: Module exports

### Binary Management
- **claude_binary.rs**: Claude CLI detection and management
- **claude_binary_common.rs**: Common binary utilities
- **claude_binary_unix.rs**: Unix-specific binary handling

## Key Features

### Proxy Service
- Local HTTP proxy server (127.0.0.1:3128)
- Network proxy support (SOCKS5/HTTP)
- Endpoint failover and load balancing
- Request logging and token analytics
- Real-time statistics monitoring

### Claude CLI Integration
- Process spawning and management
- Streaming output capture
- Project hiding/restoration
- Session checkpoint system

### Database Operations
- SQLite with automatic migrations
- Query optimization and indexing
- Data persistence and retrieval

### Security & Performance
- Type-safe command interfaces
- Comprehensive error handling
- Resource cleanup and memory management
- Async/await throughout

## Development Notes

- All commands use `Result<T, String>` error handling pattern
- Proxy system is completely isolated from other modules
- Database operations use prepared statements for security
- Process management includes graceful cleanup
- Async runtime uses Tokio throughout

### Build Configuration
- Release builds use aggressive optimizations
- Custom protocol for production builds
- Static linking for deployment
- Cross-platform compatibility support

### Testing
- Unit tests for individual modules
- Integration tests for command interfaces
- Performance testing for proxy service
- Memory leak prevention checks