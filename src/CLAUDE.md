# CLAUDE.md

## Frontend Source Directory

This directory contains the complete React TypeScript frontend for Claude Suite.

## Directory Structure

### Core Application
- **App.tsx**: Main application component with routing and layout
- **main.tsx**: Application entry point and React root rendering
- **styles.css**: Global styles and Tailwind CSS imports

### Components (`components/`)
- **UI Components**: Complete set of reusable UI components
- **Feature Components**: Specific feature implementations
- **Proxy Components**: Proxy service management interface
- **Agent Components**: Agent creation and management interface
- **Session Components**: Claude interaction and session management

### Contexts (`contexts/`)
- **ThemeContext**: OKLCH color space-based theme system
- Global state management providers

### Hooks (`hooks/`)
- **useTranslation**: Chinese-first internationalization
- **useProxy**: Proxy service management
- Custom React hooks for complex state logic

### Internationalization (`i18n/`)
- **locales/**: Translation files (zh.json, en.json)
- **index.ts**: i18next configuration

### Types (`types/`)
- **hooks.ts**: Hook-related TypeScript types
- **proxy.ts**: Proxy service TypeScript types
- Comprehensive type definitions for all interfaces

### Utilities (`lib/`)
- **api.ts**: Type-safe Tauri invoke API layer
- **proxyApi.ts**: Proxy service API封装
- **utils.ts**: Common utility functions
- **errorHandler.ts**: Error handling utilities
- **outputCache.ts**: Output caching mechanisms

### Assets (`assets/`)
- **nfo/**: Application assets and media files
- **react.svg**: React logo
- **shimmer.css**: Shimmer effect styles

## Key Features

### Proxy System Integration
- Complete proxy service management interface
- Real-time proxy status monitoring
- Endpoint configuration and testing
- Usage statistics and log viewing

### Internationalization
- Chinese-first localization strategy
- Comprehensive translation coverage
- Automatic language detection

### Theme System
- OKLCH color space implementation
- Light/dark theme support
- WCAG-compliant contrast ratios

### Component Architecture
- Modular component design
- Type-safe props and state
- Comprehensive error handling

## Development Notes

- All components use TypeScript with strict type checking
- Theme switching is handled through ThemeContext
- Proxy functionality is fully integrated with the backend
- Chinese text is used directly in components for performance