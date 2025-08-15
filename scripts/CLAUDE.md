# CLAUDE.md

## Build Scripts Directory

This directory contains automated build scripts for Claude Suite development and distribution.

## Directory Structure

### Build Scripts
- **build-executables.js**: Executable building and packaging script
- **fetch-and-build.js**: Dependency fetching and building script
- **prepare-bundle-native.js**: Native bundle preparation script
- **README.md**: Build scripts documentation and usage guide

## Script Functions

### build-executables.js
- Builds the complete Claude Suite application
- Packages executables for distribution
- Handles Windows-specific packaging
- Creates MSI and NSIS installers
- Optimizes build artifacts

### fetch-and-build.js
- Fetches required dependencies
- Builds native components
- Handles third-party library integration
- Manages build dependencies
- Prepares build environment

### prepare-bundle-native.js
- Prepares native bundle components
- Handles native dependencies
- Configures native packaging
- Manages bundle resources
- Optimizes native components

## Build Process

### Development Build
```bash
npm run tauri dev  # Development with hot reload
```

### Production Build
```bash
npm run tauri build  # Complete production build
```

### Build Script Execution
- Scripts are executed by Tauri build process
- Automated dependency resolution
- Native component compilation
- Package creation and signing
- Distribution preparation

## Configuration

### Build Environment
- Node.js runtime required
- Rust toolchain required
- Windows build tools required
- Tauri CLI required
- Proper environment variables set

### Build Dependencies
- Tauri framework and plugins
- Rust crates and libraries
- Node.js packages and modules
- Native system libraries
- Build tools and utilities

## Best Practices

### Script Development
- Use modern JavaScript/Node.js features
- Implement proper error handling
- Add logging and debugging output
- Support different build environments
- Include proper documentation

### Build Optimization
- Parallelize build tasks where possible
- Cache build artifacts
- Use incremental builds
- Optimize build order
- Monitor build performance

### Security
- Validate all external dependencies
- Use secure download methods
- Verify checksums and signatures
- Implement proper access controls
- Follow security best practices

## Troubleshooting

### Common Issues
- Missing build dependencies
- Incorrect environment configuration
- Network connectivity issues
- Permission problems
- Build tool conflicts

### Debug Steps
- Check build logs for errors
- Verify environment setup
- Test individual components
- Check network connectivity
- Verify file permissions

## Maintenance

### Script Updates
- Keep dependencies updated
- Test with new Tauri versions
- Update for new platform requirements
- Fix reported issues
- Add new features as needed

### Documentation
- Keep README files updated
- Document new features
- Include usage examples
- Document known issues
- Provide troubleshooting guidance