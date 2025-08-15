# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Claude Suite is a comprehensive desktop GUI application for Claude CLI, built with Tauri (Rust backend) and React TypeScript frontend. It provides an intuitive interface for AI-powered development workflows, project management, session handling, and MCP (Model Context Protocol) server management.

The application features a powerful proxy system for API management, comprehensive agent support, and extensive internationalization with Chinese-first localization.

## Core Architecture

### Frontend (React/TypeScript)
- **Main App**: Multi-view application managing projects, sessions, agents, and settings
- **Core Components**: 
  - `FloatingPromptInput`: Central input interface with clipboard image support and thinking modes
  - `ClaudeCodeSession`: Real-time Claude interaction interface with session resumption and checkpoint management
  - `CCAgents`: Agent creation and management system with GitHub integration
  - `MCPManager`: MCP server configuration, testing, and project-specific management
  - `RelayStationManager`: Complete proxy/relay station management system with local proxy service
  - `Settings`: Multi-tab configuration UI with theme switching, hooks, storage, and advanced settings
  - `HooksEditor`: Advanced shell command hooks for tool events with regex matching and templates
  - `StorageTab`: SQLite database viewer/editor for agent data and session history
  - `LanguageSelector`: Multi-language support with Chinese-first localization
  - `ClaudeStatusIndicator`: Real-time status monitoring for Claude processes
  - `ProviderManager`: Provider configuration and management system for API switching
  - `SlashCommandsManager`: Custom slash command system with autocomplete
  - `UsageDashboard`: Usage statistics and metrics tracking interface

### Frontend Architecture
- **Context Management**: 
  - `ThemeContext`: OKLCH color space-based theme system with localStorage persistence
- **Custom Hooks**: 
  - `useTranslation`: Chinese-first internationalization with fallback support
  - `useProxy`: Proxy service management and monitoring
- **State Management**: React Context providers for theme, output caching, and i18n
- **API Layer**: Type-safe Tauri invoke-based communication (`src/lib/api.ts`) with comprehensive error handling

### Backend (Rust/Tauri)
- **Commands Architecture**: Modular command handlers in `src-tauri/src/commands/`
  - `claude.rs`: Core Claude CLI integration with process lifecycle management and project hiding/restoration
  - `agents.rs`: Agent execution with GitHub integration and process monitoring
  - `mcp.rs`: MCP server lifecycle, configuration, and health monitoring
  - `clipboard.rs`: Clipboard image handling with temporary file management
  - `storage.rs`: SQLite database operations with query optimization
  - `slash_commands.rs`: Custom slash command system with autocomplete
  - `usage.rs`: Usage statistics and metrics tracking
  - `provider.rs`: Provider configuration management for API switching
  - `proxy.rs`: Complete proxy service management with local proxy server
- **Additional Modules**:
  - `checkpoint/`: Session checkpoint management system with state persistence
  - `process/`: Process registry and lifecycle management
  - `claude_binary.rs`: Claude CLI binary detection and management
  - `proxy/`: Complete proxy service implementation with HTTP server, endpoint management, and statistics

## Proxy System Architecture

### Local Proxy Service
- **HTTP Proxy Server**: Local proxy server (127.0.0.1:3128) for Claude API requests
- **Network Proxy Support**: SOCKS5 and HTTP proxy support for request forwarding
- **Endpoint Management**: Multiple API endpoints with failover and load balancing
- **Request Logging**: Complete request/response logging with token usage tracking
- **Real-time Statistics**: Live monitoring of proxy performance and usage metrics

### Proxy Features
- **Transparent Proxy**: 100% compatible with Claude API specification
- **Failover Mechanism**: Automatic endpoint switching on failure
- **Load Balancing**: Support for priority, round-robin, and weighted strategies
- **Token Analytics**: Automatic token usage extraction and cost estimation
- **Export Capabilities**: Log and statistics export in JSON/CSV formats

## Data Flow Architecture

1. **Frontend → Backend**: Type-safe Tauri `invoke()` with comprehensive error handling
2. **Backend → CLI**: Process spawning with streaming output capture and health monitoring
3. **Proxy Service**: Local HTTP proxy for API request management and monitoring
4. **Database**: SQLite with automatic migrations and query optimization
5. **File System**: Scoped access with security policies (`$HOME/**`, `$TEMP/**`, `$TMP/**`)
6. **Image Pipeline**: Clipboard → Base64 → Temp files → Claude CLI paths with UNC path handling
7. **Project Management**: Hidden projects list stored in `~/.claude/hidden_projects.json`

## Development Commands

### Frontend Development (BUILD ONLY)
```bash
# Build frontend only
bun run build

# Alternative build method
npm run build

# Type checking
bunx tsc --noEmit

# Alternative type checking
npx tsc --noEmit
```

### Tauri Development (BUILD ONLY)
```bash
# Build complete release application (REQUIRED for cross-device compatibility)
bun run tauri build

# Build Rust backend only (debug)
cd src-tauri && cargo build

# Build Rust backend only (release with optimizations)
cd src-tauri && cargo build --release --features custom-protocol

# Verify compilation without building
cd src-tauri && cargo check

# Run Rust tests (compilation only)
cd src-tauri && cargo test

# Check Rust code formatting
cd src-tauri && cargo fmt --check

# Run Rust linter
cd src-tauri && cargo clippy
```

### Critical Build Requirements
- **ALWAYS use `bun run tauri build` for production/testing** - ensures cross-device compatibility
- **Bun is required for all builds** - npm builds may cause compatibility issues on other devices
- **Release builds use aggressive optimizations** - opt-level="z", LTO, strip symbols

### Key Build Outputs
- Executable: `src-tauri/target/release/claude-suite.exe`
- MSI Installer: `src-tauri/target/release/bundle/msi/Claude Suite_1.0.0_x64_en-US.msi`
- NSIS Installer: `src-tauri/target/release/bundle/nsis/Claude Suite_1.0.0_x64-setup.exe`

## Architecture Patterns

### Frontend-Backend Communication
All communication uses Tauri's type-safe `invoke()` pattern:
```typescript
// Frontend with error handling
const result = await invoke<ReturnType>('command_name', { param: value });

// Backend with Result pattern
#[command]
async fn command_name(param: Type) -> Result<ReturnType, String>
```

### State Management
- **Global State**: React Context providers with TypeScript integration
- **Local State**: Component-specific state with hooks
- **Persistent State**: SQLite database with automatic migrations
- **Theme State**: OKLCH color space with localStorage persistence

### Error Handling Strategy
- **Rust Backend**: Comprehensive `Result<T, String>` pattern with detailed error messages
- **Frontend**: Type-safe error handling with user-friendly alerts
- **Process Management**: Graceful cleanup and recovery mechanisms

### Project Management System
- **Project Listing**: Dynamic scanning of `~/.claude/projects` directory
- **Project Hiding**: Non-destructive removal from project list using `hidden_projects.json`
- **Project Restoration**: Ability to restore hidden projects back to the list
- **File Preservation**: All project files and sessions are preserved when "deleting" projects

## Theme System

### OKLCH Color Space Implementation
```css
/* Enhanced theme with OKLCH color space for better perception */
:root, .dark {
  --color-background: oklch(0.12 0.01 240);
  --color-foreground: oklch(0.98 0.01 240);
  --color-muted-foreground: oklch(0.68 0.01 240);
}

.light {
  --color-background: oklch(0.99 0.005 240);
  --color-foreground: oklch(0.08 0.01 240);
  --color-muted-foreground: oklch(0.45 0.01 240);
}
```

### Theme Features
- **Dual Theme Support**: Light and dark themes with instant switching
- **Enhanced Contrast**: Improved readability in light theme with optimized contrast ratios
- **Backdrop Effects**: Advanced backdrop-blur with proper transparency handling
- **Chinese Font Support**: Comprehensive Chinese font stack with fallbacks
- **Accessibility**: WCAG-compliant contrast ratios (4.5:1 minimum)

## Internationalization

### Chinese-First Strategy
- **Primary Language**: Chinese (zh) with comprehensive UI translation
- **Fallback Strategy**: Chinese → English for all missing translations
- **Detection Order**: localStorage → navigator → htmlTag
- **Implementation**: Direct Chinese text in components for better performance
- **Resources**: Comprehensive translation files in `src/i18n/locales/`

### Localization Implementation
```typescript
// i18n configuration
fallbackLng: 'zh',
lng: 'zh',
detection: {
  order: ['localStorage', 'navigator', 'htmlTag'],
  caches: ['localStorage'],
}
```

## Dependencies and Technology Stack

### Frontend Stack
- **React 18.3.1**: Latest React with concurrent features
- **TypeScript 5.6.2**: Enhanced type safety and modern features
- **Tailwind CSS 4.1.8**: Latest utility-first CSS framework with Vite plugin
- **Tauri 2.1.1**: Modern Rust-based desktop framework
- **Framer Motion 12.0.0-alpha.1**: Smooth animations and transitions
- **Radix UI**: Accessible component primitives for dialogs, dropdowns, selects, tabs, tooltips
- **i18next 25.3.2**: Comprehensive internationalization with browser language detection
- **React Hook Form 7.54.2**: Form handling with Zod validation
- **@uiw/react-md-editor**: Markdown editing capabilities
- **React Syntax Highlighter**: Code syntax highlighting support

### Backend Stack
- **Rust 2021 Edition**: Modern Rust with async/await throughout
- **Tauri 2.x**: Desktop framework with comprehensive plugin system (shell, dialog, fs, process, updater, notification, clipboard-manager, global-shortcut, http)
- **SQLite (Rusqlite 0.32)**: Embedded database with bundled support
- **Tokio**: Async runtime for concurrent operations
- **Serde**: JSON serialization/deserialization with derive macros
- **Reqwest 0.12**: HTTP client for API communications and proxy support
- **Axum 0.7**: HTTP server framework for local proxy service
- **Chrono 0.4**: Date and time handling with serialization
- **Regex**: Pattern matching for hooks and content processing
- **Anyhow**: Error handling and context management
- **Base64 0.22**: Encoding for image clipboard operations
- **UUID 1.6**: Unique identifier generation with v4 and serde features
- **Tempfile**: Temporary file management for clipboard images
- **Zstd 0.13**: Compression for data storage optimization
- **Dashmap 5.5**: Concurrent HashMap for proxy caching
- **Tower 0.4**: Middleware framework for proxy service

### Build and Development
- **Bun**: Primary package manager (REQUIRED for cross-device compatibility)
- **Vite 6.0.3**: Fast development server and build tool with code splitting
- **Cargo**: Rust package manager with release optimizations
- **TypeScript Compiler**: Strict type checking and compilation

## Security Configuration

### Tauri Security Policies
```json
{
  "security": {
    "csp": "default-src 'self'; img-src 'self' asset: https://asset.localhost blob: data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-eval'",
    "assetProtocol": {
      "enable": true,
      "scope": ["**"]
    }
  }
}
```

### Filesystem Access
- **Allowed Scopes**: `$HOME/**`, `$TEMP/**`, `$TMP/**`
- **Permitted Operations**: readFile, writeFile, readDir, copyFile, createDir, removeDir, removeFile, renameFile, exists
- **Image Handling**: Temporary file storage with automatic cleanup

## Performance Optimizations

### Memory Management
- **Frontend Circular Buffering**: Prevents memory leaks in streaming operations
- **Backend Resource Cleanup**: Automatic cleanup of processes and temporary files
- **Database Optimization**: Efficient queries with proper indexing
- **Image Processing**: Optimized clipboard handling with temporary storage
- **Proxy Service**: Efficient connection pooling and request routing

### Build Optimizations
- **Code Splitting**: Manual chunks for vendor libraries and features (react-vendor, ui-vendor, editor-vendor, syntax-vendor, tauri, utils)
- **Rust Release Optimization**: Aggressive size optimization with LTO and symbol stripping (opt-level="z", lto=true, strip=true, panic="abort")
- **Chunk Size Management**: 2MB warning limit with strategic code splitting
- **Bundle Analysis**: ESBuild minification with CSS minification and ES2020 target

## Testing Strategy

### Development Testing Policy
**IMPORTANT**: This project enforces a strict build-only testing policy. Running applications or previewing during development is strictly prohibited to maintain code quality and prevent potential issues.

### Allowed Testing Methods
```bash
# Frontend build testing (no preview)
bun run build        # Build and verify frontend compilation
bunx tsc --noEmit    # Type checking only
npm run build        # Alternative build method
npx tsc --noEmit     # Alternative type checking

# Backend build testing (no execution)
cd src-tauri && cargo build           # Debug build compilation
cd src-tauri && cargo build --release # Release build compilation
cd src-tauri && cargo check           # Verify compilation without building
cd src-tauri && cargo test             # Unit tests only (no application execution)

# Complete application build testing
bun run tauri build    # Full release build (recommended for final verification)
```

### Prohibited Actions
- ❌ **NO application running**: `bun run dev`, `npm run dev`, `bun run tauri dev`
- ❌ **NO preview modes**: `bun run preview`, `npm run preview`
- ❌ **NO direct execution**: `cargo run`, `node dist/index.js`
- ❌ **NO browser launching**: Manual browser testing of built applications
- ❌ **NO desktop application execution**: Running built `.exe` or installers

### Build Verification Process
1. **Frontend Verification**: Run `bun run build` and confirm successful compilation
2. **Backend Verification**: Run `cd src-tauri && cargo build` and confirm successful compilation
3. **Type Safety**: Run `bunx tsc --noEmit` and confirm no type errors
4. **Final Integration**: Run `bun run tauri build` for complete build verification
5. **Code Quality**: Run linters and formatters to maintain code standards

### Code Quality Verification
```bash
# Frontend code quality
bunx tsc --noEmit     # Type checking
npm run lint          # If linting is configured

# Backend code quality
cd src-tauri && cargo fmt --check    # Formatting check
cd src-tauri && cargo clippy          # Linting
cd src-tauri && cargo test            # Unit tests
```

### Proxy System Testing
- **Build Testing**: Verify proxy modules compile successfully with `cargo build`
- **Type Safety**: Ensure all proxy types are correctly implemented
- **Integration Testing**: Verify proxy integrates correctly with main application
- **Configuration Testing**: Test proxy configuration parsing and validation through build

## Git 提交规范

### Conventional Commits 规范

本项目严格遵循 Conventional Commits 规范，使用中文编写提交信息，并加入适当的 emoji 以增强可读性。当完成较大的错误修复或功能添加时，**必须**使用此规范进行 git 提交。

### 提交类型和对应 emoji

#### 主要类型
- 🎉 **init**: 初始化项目或结构
- 🚀 **release**: 发布新版本
- ✨ **feat**: 添加新功能
- 🐛 **fix**: 修复 bug
- 📝 **docs**: 文档修改
- ♻️ **refactor**: 代码重构
- ⚡ **perf**: 性能优化
- 🎨 **style**: 代码风格修改
- 🧑‍💻 **dx**: 优化开发体验
- 🔨 **workflow**: 工作流程修改
- 🧪 **test**: 测试相关修改
- 🤖 **ci**: CI/CD 配置修改
- 📦 **build**: 构建系统或依赖修改

#### 特殊类型
- 🚨 **breaking**: 破坏性变更（在类型后加上 `!`）
- 🔒 **security**: 安全相关修复

### 提交信息格式

```
<emoji> <类型>[<作用域>]: <描述>

[可选的详细描述]

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

### 提交示例

#### 功能添加
```
✨ feat(proxy): 添加本地 HTTP 代理服务器

实现了一个完整的本地 HTTP 代理服务器，支持 Claude API 请求转发。
包含请求日志记录、性能统计和端点管理功能。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

#### 错误修复
```
🐛 fix(proxy): 修复非流式转流式时的重复内容问题

修复了代理服务器在将非流式响应转换为流式响应时，
出现重复回复内容的 bug。通过改进 SSE 事件解析逻辑，
避免重复处理相同的数据块。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

#### 文档更新
```
📝 docs: 更新项目开发指南和测试策略

重写了 CLAUDE.md 文件，明确了构建测试策略，
禁止在开发过程中运行应用程序，只允许通过构建命令进行验证。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

#### 破坏性变更
```
🚨 feat(proxy)!: 移除旧的代理配置格式

完全重构了代理配置系统，使用新的 JSON 格式。
旧的配置文件将不再兼容，需要手动迁移。

BREAKING CHANGE: 代理配置格式发生重大变化，
需要更新所有现有的代理配置文件。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

### 自动提交工具

项目提供了自动提交脚本，位于 `scripts/auto-commit.sh`：

```bash
# 基本用法
./scripts/auto-commit.sh <类型> <描述> [作用域]

# 示例
./scripts/auto-commit.sh feat "添加代理服务器功能" proxy
./scripts/auto-commit.sh fix "修复内存泄漏问题"
```

脚本功能：
- 自动分析变更统计
- 根据类型自动选择 emoji
- 交互式提交信息生成
- 支持详细描述输入
- 自动添加签名信息
- 可选的远程推送功能

### 提交规则

1. **使用祈使句和现在式**
2. **主题行结尾不加句号**
3. **用空白行分隔主题和正文**
4. **解释做什么和为什么，而不是如何做**
5. **包含适当的 emoji**
6. **使用中文编写**
7. **必须包含签名信息**

### 提交前检查清单

- [ ] 代码编译通过（`bun run build` + `cargo build`）
- [ ] 所有测试通过（`cargo test`）
- [ ] 提交信息符合规范
- [ ] 包含了必要的签名信息
- [ ] 破坏性变更已正确标记

### 强制提交时机

在以下情况下**必须**进行 git 提交：

1. **完成功能开发**：新功能实现并测试通过
2. **修复重大 bug**：解决了影响用户体验的问题
3. **重构完成**：代码结构优化完成
4. **文档更新**：重要的文档变更
5. **性能优化**：显著的性能改进
6. **发布准备**：版本发布前的最终提交

### 提交工作流程

1. 完成代码修改和构建测试
2. 运行 `git status` 查看变更
3. 使用 `./scripts/auto-commit.sh` 或手动创建提交信息
4. 验证提交信息格式正确
5. 推送到远程仓库（可选）

## Development Workflow

### Critical Development Practices
1. **BUILD-ONLY TESTING**: All testing must be done through build commands only - NO running applications
2. **Bun is required for all builds** - Ensures cross-device compatibility
3. **Always use `bun run tauri build` for final verification** - Ensures complete build compatibility
4. **Test compilation at each stage**: frontend → backend → integration → release
5. **Memory leak prevention** - Monitor compilation output for warnings and errors
6. **Proxy service testing** - Verify proxy modules compile successfully
7. **Update directory-specific CLAUDE.md files** - When adding new content or functionality, proactively update the CLAUDE.md file in the corresponding directory to provide specific guidance for that module
8. **FOLLOW GIT COMMIT STANDARDS**: Always use Conventional Commits规范 for提交 - use provided scripts or manual format with emoji and Chinese descriptions

### File Structure Patterns
- **Commands**: Each feature has its own command module in `src-tauri/src/commands/`
- **Components**: Organized by feature with comprehensive TypeScript types
- **Contexts**: Global state management with React Context
- **Hooks**: Custom hooks for complex state logic
- **Types**: Comprehensive type definitions for all interfaces
- **Proxy Module**: Complete proxy service implementation in `src-tauri/src/proxy/`

## Important Notes

### Recent Major Changes
- **Proxy System Integration**: Complete proxy service implementation with local HTTP server
- **Session Pool Removal**: All session pool functionality has been completely removed as it was deemed redundant
- **WSL Support Removal**: WSL integration has been completely removed to simplify the codebase
- **Project Management**: "Delete" project now means hiding from list while preserving all files
- **Application Rebranding**: Renamed from "Claudia" to "Claude Suite"

### Cross-Platform Compatibility
- **Windows-specific optimizations**: Process handling and file path management
- **Path Handling**: Proper handling of different OS path separators
- **UNC Path Support**: Automatic stripping of Windows UNC prefixes
- **Proxy Service**: Windows-optimized HTTP proxy server with SOCKS5 support

### Deployment Considerations
- **Installer Generation**: Both MSI and NSIS installers are generated
- **Security Scanning**: CSP policies and filesystem restrictions
- **Version Management**: Automatic version handling in build process
- **Proxy Service**: Automatic startup and integration with desktop application

### Known Limitations
- **OKLCH Color Space**: Requires modern browser support (Chrome 88+, Firefox 113+)
- **Backdrop Filter**: Browser support required for advanced transparency effects
- **Proxy Service**: Currently optimized for Windows environment

## Troubleshooting

### Common Issues
1. **Build Compatibility Issues**: Always use `bun run tauri build` for cross-device compatibility
2. **Theme Switching Problems**: Verify ThemeContext is properly wrapped around components
3. **Font Rendering**: Ensure Chinese fonts are properly loaded in CSS
4. **Multiline Content Send Failures**: Fixed in `claude.rs` with proper command line escaping
5. **Proxy Service Issues**: Check proxy configuration and network connectivity

### Build Verification Commands
```bash
# Check Rust compilation
cd src-tauri && cargo check

# Check TypeScript compilation
bunx tsc --noEmit

# Monitor build warnings and errors
# Review compilation output for issues

# Theme verification
# Check CSS custom properties in compiled output

# Proxy service verification
# Verify proxy modules compile successfully
```

This documentation reflects the current state of the project with comprehensive proxy system integration, recent major cleanups including session pool removal, WSL removal, and project management improvements. The application now focuses on core Claude CLI integration with a streamlined, maintainable architecture and advanced proxy capabilities.