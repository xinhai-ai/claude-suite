# Git 提交规范指南

## Conventional Commits 规范

本项目遵循 Conventional Commits 规范，使用中文编写提交信息，并加入适当的 emoji 以增强可读性。

## 提交类型

### 主要类型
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
- 🔄 **merge**: 合并分支
- ⏪ **revert**: 撤销之前的提交

### 特殊类型
- 🚨 **breaking**: 破坏性变更（在类型后加上 `!`）
- 🔒 **security**: 安全相关修复

## 提交信息格式

```
<类型>[<作用域>]: <描述>

[可选的详细描述]

[可选的脚注]
```

## 示例

### 功能添加
```
✨ feat(proxy): 添加本地 HTTP 代理服务器

实现了一个完整的本地 HTTP 代理服务器，支持 Claude API 请求转发。
包含请求日志记录、性能统计和端点管理功能。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

### 错误修复
```
🐛 fix(proxy): 修复非流式转流式时的重复内容问题

修复了代理服务器在将非流式响应转换为流式响应时，
出现重复回复内容的 bug。通过改进 SSE 事件解析逻辑，
避免重复处理相同的数据块。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

### 文档更新
```
📝 docs: 更新项目开发指南和测试策略

重写了 CLAUDE.md 文件，明确了构建测试策略，
禁止在开发过程中运行应用程序，只允许通过构建命令进行验证。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

### 性能优化
```
⚡ perf(proxy): 优化代理服务器的内存使用

通过改进连接池管理和请求缓冲机制，
减少了代理服务器的内存占用，提升了并发处理能力。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

### 重构
```
♻️ refactor: 重构代理服务器的配置管理

将配置管理逻辑从主服务器模块中分离出来，
创建了独立的配置管理模块，提高了代码的可维护性。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

### 破坏性变更
```
🚨 feat(proxy)!: 移除旧的代理配置格式

完全重构了代理配置系统，使用新的 JSON 格式。
旧的配置文件将不再兼容，需要手动迁移。

BREAKING CHANGE: 代理配置格式发生重大变化，
需要更新所有现有的代理配置文件。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```

## 自动提交规则

在完成较大的错误修复或功能添加后，应该自动提交更改。提交信息应该：

1. **使用祈使句和现在式**
2. **主题行结尾不加句号**
3. **用空白行分隔主题和正文**
4. **解释做什么和为什么，而不是如何做**
5. **包含适当的 emoji**
6. **使用中文编写**

## 提交前检查清单

- [ ] 代码编译通过
- [ ] 所有测试通过
- [ ] 提交信息符合规范
- [ ] 包含了必要的签名信息
- [ ] 破坏性变更已正确标记

## 自动提交脚本示例

```bash
#!/bin/bash

# 检查是否有变更
if [ -z "$(git status --porcelain)" ]; then
    echo "没有变更需要提交"
    exit 0
fi

# 添加所有变更
git add .

# 分析变更类型并生成提交信息
# 这里应该根据实际的变更内容生成合适的提交信息

# 提交
git commit -m "$(cat <<'EOF'
✨ feat: 添加新功能

详细描述功能的内容和目的。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
EOF
)"
```

## 当前项目变更分析

基于当前的 git diff，主要变更包括：

1. **代理系统修复** (`src-tauri/src/proxy/request_handler.rs`)
   - 修复了非流式转流式时的重复内容问题
   - 改进了 SSE 事件解析逻辑，避免重复处理
   - 添加了更好的错误处理和日志记录

2. **前端优化** (`src/hooks/useProxy.ts`)
   - 优化了代理日志加载逻辑
   - 添加了数据清空机制，避免数据累积
   - 改进了分页和过滤功能

3. **文档更新** (`CLAUDE.md`)
   - 更新了项目概述和架构描述
   - 添加了代理系统相关文档
   - 实施了构建测试策略

4. **新增目录文档**
   - 为各个主要目录添加了专门的 CLAUDE.md 文件

建议的提交信息：
```
🐛 fix(proxy): 修复非流式转流式时的重复内容问题

修复了代理服务器在将非流式响应转换为流式响应时出现重复回复内容的 bug。
通过改进 SSE 事件解析逻辑，避免重复处理相同的数据块，并添加了更好的错误处理。

同时优化了前端的代理日志加载逻辑，添加了数据清空机制避免累积，
并更新了项目文档以反映最新的代理系统功能。

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>
```