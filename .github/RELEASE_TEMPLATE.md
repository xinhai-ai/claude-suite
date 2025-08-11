# Release Notes Template

This template can be used when creating releases through GitHub Actions. Copy and modify the content below for the `release_notes` input parameter.

## 📋 Standard Template

```markdown
## 🎉 Claude Suite 新版本发布

### ✨ 主要新功能

#### 🚀 功能模块名称
- **功能点1**: 功能描述
- **功能点2**: 功能描述
- **功能点3**: 功能描述

### 🔧 功能增强
- 增强点1
- 增强点2
- 增强点3

### 🐛 Bug 修复
- 修复了XX问题
- 解决了XX异常
- 优化了XX体验

### 💡 技术改进
- 技术改进1
- 技术改进2
- 性能优化等

### ⚠️ 重要提醒
> **注意**: 如有特殊注意事项，请在此说明。

### 🐛 问题反馈
如遇到任何问题，请在 GitHub Issues 中反馈。
```

## 🎯 中转站功能更新模板

```markdown
## 🎉 Claude Suite 新版本发布

### ✨ 主要新功能

#### 🚀 中转站管理系统
- **导入导出功能**: 支持中转站配置的导入导出，方便配置迁移和备份
- **详细配置选项**: 提供更丰富的中转站配置项，支持精细化管理
- **多API提供商支持**: 支持多种API提供商配置
- **配置管理优化**: 改进配置界面，操作更加直观便捷

### 🔧 功能增强
- 优化用户界面交互体验
- 完善错误处理和用户反馈机制
- 提升配置管理的稳定性

### 🐛 UI Bug 修复
- 修复多个界面显示问题
- 解决交互异常情况
- 优化布局和视觉效果

### ⚠️ 重要提醒
> **注意**: 本版本主要在 Windows 平台进行了测试。**macOS 和 Linux 平台尚未充分测试**，如遇问题请及时反馈。

### 🐛 问题反馈
如遇到任何问题，请在 GitHub Issues 中反馈。
```

## 🔧 Usage Instructions

1. When triggering the release workflow in GitHub Actions, you can:
   - Leave `release_notes` empty to use the default template
   - Paste your custom release notes in the `release_notes` field
   - Toggle `include_changelog` to include/exclude automatic changelog links

2. The workflow will automatically:
   - Use custom notes if provided
   - Fall back to default template if custom notes are empty
   - Include download instructions and build information
   - Add changelog links if enabled

3. Supported markdown features:
   - Headers (##, ###)
   - Lists (- item)
   - Bold (**text**)
   - Blockquotes (> text)
   - Links [text](url)
   - Emojis 🎉🚀🔧🐛