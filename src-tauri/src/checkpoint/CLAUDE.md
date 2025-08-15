# CLAUDE.md

## Checkpoint System Directory

This directory contains the session checkpoint management system for Claude Suite.

## Directory Structure

### Core Components
- **manager.rs**: Checkpoint lifecycle management
- **state.rs**: Checkpoint state persistence
- **storage.rs**: Checkpoint data storage operations
- **mod.rs**: Module exports and public interface

## Key Features

### Checkpoint Management (`manager.rs`)
- Automatic checkpoint creation
- Manual checkpoint creation
- Checkpoint restoration
- Checkpoint deletion and cleanup
- Checkpoint listing and querying

### State Management (`state.rs`)
- Session state serialization
- Checkpoint metadata management
- State compression and optimization
- Version control for checkpoints
- State validation and integrity

### Storage Operations (`storage.rs`)
- File-based checkpoint storage
- Checkpoint data compression
- Storage optimization and cleanup
- Checkpoint migration and compatibility
- Backup and restore functionality

## Data Structures

### Checkpoint Information
- Checkpoint ID and timestamp
- Session context and state
- Project and user information
- Checkpoint size and metadata
- Checkpoint tags and descriptions

### State Representation
- Session conversation history
- Project file states
- User preferences and settings
- Agent and MCP configurations
- Checkpoint relationships

## Performance Features

### Storage Optimization
- Efficient data compression
- Delta compression for similar checkpoints
- Automatic cleanup of old checkpoints
- Storage quota management
- Fast checkpoint creation and restoration

### Memory Management
- Efficient state serialization
- Memory-mapped file access
- Streaming state processing
- Automatic resource cleanup
- Memory leak prevention

## Development Notes

### Architecture Patterns
- Immutable checkpoint design
- Efficient state serialization
- Comprehensive error handling
- Type-safe interfaces
- Testable components

### Best Practices
- Use Result types for error handling
- Implement proper resource cleanup
- Validate checkpoint integrity
- Use efficient compression algorithms
- Implement proper access controls
- Monitor storage usage
- Test checkpoint restoration

### Integration Points
- Session management system
- Project management system
- User preference system
- Agent and MCP systems
- File system integration