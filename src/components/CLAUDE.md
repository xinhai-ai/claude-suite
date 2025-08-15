# CLAUDE.md

## Components Directory

This directory contains all React components for the Claude Suite frontend application.

## Directory Structure

### Core UI Components (`ui/`)
- **button.tsx**: Button component with variants
- **card.tsx**: Card component for content grouping
- **dialog.tsx**: Modal dialog component
- **dropdown-menu.tsx**: Dropdown menu component
- **input.tsx**: Input field component
- **label.tsx**: Label component for form elements
- **select.tsx**: Select dropdown component
- **tabs.tsx**: Tab navigation component
- **tooltip.tsx**: Tooltip component
- **switch.tsx**: Toggle switch component
- **checkbox.tsx**: Checkbox component
- **radio-group.tsx**: Radio button group
- **progress.tsx**: Progress indicator component
- **scroll-area.tsx**: Scrollable area component
- **popover.tsx**: Popover component
- **toast.tsx**: Toast notification component
- **table.tsx**: Table component for data display
- **pagination.tsx**: Pagination component
- **split-pane.tsx**: Split pane layout component

### Feature Components
- **FloatingPromptInput.tsx**: Main input interface with clipboard support
- **ClaudeCodeSession.tsx**: Real-time Claude interaction interface
- **CCAgents.tsx**: Agent creation and management system
- **MCPManager.tsx**: MCP server configuration interface
- **RelayStationManager.tsx**: Complete proxy/relay station management
- **Settings.tsx**: Multi-tab settings configuration
- **ProjectList.tsx**: Project management interface
- **SessionList.tsx**: Session history and management
- **RunningClaudeSessions.tsx**: Active session monitoring

### Proxy Components
- **ProxyDetails.tsx**: Proxy configuration details
- **ProxySettingsDialog.tsx**: Proxy settings configuration
- **ProxyLogDetailDialog.tsx**: Proxy log detail viewer
- **ProxyLogFilterDialog.tsx**: Proxy log filtering
- **ProxyPreLogViewer.tsx**: Proxy log preview
- **ProxyEndpointDialog.tsx**: Proxy endpoint configuration
- **RelayStationConfigDialog.tsx**: Relay station configuration

### Agent Components
- **CreateAgent.tsx**: Agent creation interface
- **AgentExecution.tsx**: Agent execution monitoring
- **AgentRunsList.tsx**: Agent run history
- **AgentRunView.tsx**: Individual agent run viewer
- **AgentRunOutputViewer.tsx**: Agent output display
- **AgentExecutionDemo.tsx**: Agent execution demo
- **GitHubAgentBrowser.tsx**: GitHub agent integration

### Session Components
- **SessionOutputViewer.tsx**: Session output display
- **TimelineNavigator.tsx**: Session timeline navigation
- **CheckpointSettings.tsx**: Checkpoint configuration
- **StreamMessage.tsx**: Streaming message display

### Utility Components
- **FilePicker.tsx**: File selection interface
- **ImagePreview.tsx**: Image preview component
- **LanguageSelector.tsx**: Language selection interface
- **IconPicker.tsx**: Icon selection component
- **MarkdownEditor.tsx**: Markdown editing interface
- **TokenCounter.tsx**: Token usage counter
- **WebviewPreview.tsx**: Web content preview
- **ToolWidgets.tsx**: Tool interface widgets
- **Topbar.tsx**: Application top navigation
- **ExecutionControlBar.tsx**: Execution control interface

### Settings Components
- **HooksEditor.tsx**: Shell command hooks editor
- **StorageTab.tsx**: Database viewer/editor
- **ClaudeBinaryDialog.tsx**: Claude CLI binary configuration
- **ClaudeVersionSelector.tsx**: Claude version selection
- **ClaudeMemoriesDropdown.tsx**: Claude memories interface
- **UsageDashboard.tsx**: Usage statistics dashboard
- **SlashCommandsManager.tsx**: Slash command management
- **ProjectSettings.tsx**: Project-specific settings

### Management Components
- **MCPAddServer.tsx**: MCP server addition
- **MCPServerList.tsx**: MCP server listing
- **MCPImportExport.tsx**: MCP configuration import/export
- **SlashCommandPicker.tsx**: Slash command selection
- **PreviewPromptDialog.tsx**: Prompt preview interface
- **ClaudeStatusIndicator.tsx**: Claude process status
- **ErrorBoundary.tsx**: Error boundary component
- **ErrorDisplay.tsx**: Error message display

## Key Features

### Proxy Integration
- Complete proxy service management interface
- Real-time proxy status monitoring
- Endpoint configuration and testing
- Usage statistics and log viewing

### Component Architecture
- Modular design with TypeScript
- Comprehensive error handling
- Theme-aware styling
- Accessibility support

### State Management
- React hooks for local state
- Context integration for global state
- Optimized re-renders
- Memory leak prevention

### Styling
- Tailwind CSS integration
- OKLCH color space support
- Responsive design
- Dark/light theme compatibility

## Development Notes

- All components use TypeScript with strict type checking
- Theme switching is handled through ThemeContext
- Error boundaries are implemented for robustness
- Components are optimized for performance
- Accessibility is a priority throughout
- Chinese localization is integrated where needed