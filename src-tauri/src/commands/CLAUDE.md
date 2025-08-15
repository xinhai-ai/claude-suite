# CLAUDE.md

## Commands Directory

This directory contains all Tauri command handlers for the Claude Suite backend.

## Directory Structure

### Core Commands
- **claude.rs**: Claude CLI integration and project management
- **agents.rs**: Agent execution and GitHub integration
- **mcp.rs**: MCP server lifecycle and configuration
- **storage.rs**: SQLite database operations
- **provider.rs**: Provider configuration and management
- **proxy.rs**: Complete proxy service management
- **usage.rs**: Usage statistics and tracking
- **about.rs**: Application information and version

### Proxy Commands
- **relay_adapters/**: Relay station adapter implementations
  - **mod.rs**: Adapter module exports
  - **custom.rs**: Custom adapter implementation
  - **newapi.rs**: NewAPI adapter
  - **yourapi.rs**: YourAPI adapter
- **relay_stations.rs**: Relay station management and coordination

### Specialized Commands
- **clipboard.rs**: Clipboard image handling and temporary file management
- **slash_commands.rs**: Custom slash command system
- **mod.rs**: Command module exports and registration

## Command Categories

### Claude CLI Integration (`claude.rs`)
- Project listing and management
- Process spawning and monitoring
- Session creation and resumption
- Checkpoint management
- Output streaming and capture
- Project hiding/restoration

### Agent Management (`agents.rs`)
- Agent creation and configuration
- GitHub agent integration
- Agent execution monitoring
- Process lifecycle management
- Output capture and display

### MCP Server Management (`mcp.rs`)
- Server configuration and testing
- Process lifecycle management
- Health monitoring
- Project-specific server management

### Proxy Service (`proxy.rs`)
- Local proxy server control
- Endpoint configuration and testing
- Request logging and statistics
- Failover and load balancing
- Network proxy support

### Database Operations (`storage.rs`)
- SQLite database management
- Query optimization
- Data persistence and retrieval
- Schema migrations

### Provider Management (`provider.rs`)
- Provider configuration CRUD operations
- API key and token management
- Provider switching and validation

### Usage Tracking (`usage.rs`)
- Token usage statistics
- Request counting and metrics
- Performance monitoring
- Cost estimation

## Key Features

### Type Safety
- All commands use `Result<T, String>` error handling
- Comprehensive TypeScript type definitions
- Input validation and sanitization
- Structured error responses

### Performance
- Async/await throughout
- Efficient database queries
- Memory management
- Connection pooling

### Security
- Input validation
- SQL injection prevention
- File system access control
- Secure credential handling

### Error Handling
- Comprehensive error messages
- Graceful failure recovery
- Logging and debugging support
- User-friendly error displays

## Development Notes

- Commands are registered in `main.rs`
- All commands must handle errors gracefully
- Database operations use prepared statements
- Process management includes cleanup
- Proxy commands are completely isolated
- Async operations use Tokio runtime

### Command Pattern
```rust
#[command]
async fn command_name(param: Type) -> Result<ReturnType, String> {
    // Input validation
    // Business logic
    // Error handling
    // Return result
}
```

### Best Practices
- Use descriptive command names
- Validate all inputs
- Handle all error cases
- Provide meaningful error messages
- Use async/await consistently
- Clean up resources properly
- Log important operations