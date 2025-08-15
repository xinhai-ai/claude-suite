# CLAUDE.md

## Proxy System Directory

This directory contains the complete proxy service implementation for Claude Suite.

## Directory Structure

### Core Components
- **server.rs**: HTTP proxy server implementation
- **client.rs**: HTTP client with network proxy support
- **config.rs**: Proxy configuration management
- **types.rs**: Proxy-related data structures
- **mod.rs**: Module exports and public interface

### Advanced Features
- **endpoint_manager.rs**: Endpoint failover and load balancing
- **request_handler.rs**: Request processing and forwarding logic
- **stats_collector.rs**: Real-time statistics collection
- **logger.rs**: Request logging and token tracking
- **database.rs**: Proxy-specific database operations
- **utils.rs**: Proxy utility functions
- **constants.rs**: Proxy system constants

## Key Features

### HTTP Proxy Server (`server.rs`)
- Local HTTP proxy server (127.0.0.1:3128)
- Claude API endpoint support (/v1/messages)
- Streaming and non-streaming response handling
- Request/response header management
- Connection pooling and keep-alive

### Network Proxy Support (`client.rs`)
- SOCKS5 proxy support
- HTTP/HTTPS proxy support
- Proxy authentication
- Connection timeout handling
- Failover and retry logic

### Configuration Management (`config.rs`)
- JSON-based configuration files
- Endpoint configuration CRUD operations
- Network proxy settings
- Load balancing strategies
- Hot configuration reload

### Endpoint Management (`endpoint_manager.rs`)
- Multiple API endpoint support
- Health monitoring and status tracking
- Automatic failover mechanisms
- Load balancing strategies (priority, round-robin, weighted)
- Circuit breaker pattern

### Request Processing (`request_handler.rs`)
- Transparent request forwarding
- Header manipulation and filtering
- Request/response body processing
- Streaming response handling
- Error handling and recovery

### Statistics Collection (`stats_collector.rs`)
- Real-time performance metrics
- Token usage tracking and analytics
- Request counting and timing
- Cost estimation and billing
- Historical data aggregation

### Logging System (`logger.rs`)
- Structured request logging
- Token usage extraction
- Performance metrics tracking
- Error logging and debugging
- Log rotation and retention

### Database Operations (`database.rs`)
- SQLite schema for proxy data
- Log entry storage and retrieval
- Statistics aggregation and querying
- Configuration persistence
- Data export functionality

## Data Structures

### Core Types (`types.rs`)
- `ProxyConfig`: Complete proxy configuration
- `ProxyEndpoint`: API endpoint configuration
- `ProxyLogEntry`: Request/response log entry
- `ProxyStats`: Usage statistics and metrics
- `ProxyStatus`: Service status information

### Configuration Schema
- Local proxy server settings
- Endpoint configurations
- Network proxy settings
- Load balancing strategies
- Logging and retention policies

## Performance Features

### Connection Management
- Connection pooling for efficiency
- Keep-alive connections
- Timeout handling
- Circuit breaker pattern
- Graceful degradation

### Memory Management
- Efficient request buffering
- Streaming response processing
- Automatic resource cleanup
- Memory leak prevention
- Concurrent request handling

### Scalability
- Asynchronous processing throughout
- Non-blocking I/O operations
- Efficient connection handling
- Horizontal scaling support
- Load distribution

## Security Features

### Request Security
- Header sanitization
- Request validation
- Authentication support
- Rate limiting
- Input sanitization

### Data Protection
- Secure credential storage
- Encrypted configuration files
- Secure logging practices
- Audit trail maintenance
- Privacy compliance

## Development Notes

### Architecture Patterns
- Modular design with clear separation of concerns
- Async/await throughout for performance
- Comprehensive error handling
- Type-safe interfaces
- Testable components

### Best Practices
- Use Result types for error handling
- Implement proper resource cleanup
- Log all important operations
- Validate all inputs
- Use connection pooling
- Implement circuit breakers
- Monitor performance metrics

### Testing Strategy
- Unit tests for individual components
- Integration tests for proxy functionality
- Performance testing under load
- Error scenario testing
- Security testing and validation