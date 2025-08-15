#!/bin/bash

# 自动提交脚本 - 遵循 Conventional Commits 规范
# 用法: ./scripts/auto-commit.sh <类型> <描述> [作用域]

set -e

# 检查参数
if [ $# -lt 2 ]; then
    echo "用法: $0 <类型> <描述> [作用域]"
    echo "示例: $0 feat '添加代理服务器功能' proxy"
    echo "类型: feat, fix, docs, refactor, perf, style, test, etc."
    exit 1
fi

COMMIT_TYPE="$1"
DESCRIPTION="$2"
SCOPE="$3"

# 检查是否有变更
if [ -z "$(git status --porcelain)" ]; then
    echo "❌ 没有变更需要提交"
    exit 0
fi

# 检查是否在正确的分支上
CURRENT_BRANCH=$(git branch --show-current)
if [ "$CURRENT_BRANCH" = "main" ]; then
    echo "⚠️  警告：您在 main 分支上，建议在功能分支上工作"
    read -p "是否继续提交? (y/N): " -n 1 -r
    echo
    if [[ ! $REPLY =~ ^[Yy]$ ]]; then
        exit 1
    fi
fi

# 获取变更统计
CHANGED_FILES=$(git diff --name-only | wc -l)
INSERTIONS=$(git diff --numstat | awk '{insertions += $1} END {print insertions}')
DELETIONS=$(git diff --numstat | awk '{deletions += $2} END {print deletions}')

echo "📊 变更统计:"
echo "   - 修改文件: $CHANGED_FILES"
echo "   - 新增行数: $INSERTIONS"
echo "   - 删除行数: $DELETIONS"

# 根据类型选择 emoji
case $COMMIT_TYPE in
    "feat") EMOJI="✨" ;;
    "fix") EMOJI="🐛" ;;
    "docs") EMOJI="📝" ;;
    "refactor") EMOJI="♻️" ;;
    "perf") EMOJI="⚡" ;;
    "style") EMOJI="🎨" ;;
    "test") EMOJI="🧪" ;;
    "ci") EMOJI="🤖" ;;
    "build") EMOJI="📦" ;;
    "workflow") EMOJI="🔨" ;;
    "dx") EMOJI="🧑‍💻" ;;
    "revert") EMOJI="⏪" ;;
    "merge") EMOJI="🔄" ;;
    "init") EMOJI="🎉" ;;
    "release") EMOJI="🚀" ;;
    "breaking") EMOJI="🚨" ;;
    "security") EMOJI="🔒" ;;
    *) EMOJI="📝" ;;
esac

# 构建提交主题
if [ -n "$SCOPE" ]; then
    SUBJECT="$EMOJI $COMMIT_TYPE($SCOPE): $DESCRIPTION"
else
    SUBJECT="$EMOJI $COMMIT_TYPE: $DESCRIPTION"
fi

echo ""
echo "📝 准备提交:"
echo "   - 主题: $SUBJECT"
echo ""

# 询问详细描述
read -p "是否添加详细描述? (y/N): " -n 1 -r
echo
if [[ $REPLY =~ ^[Yy]$ ]]; then
    echo "请输入详细描述 (Ctrl+D 结束):"
    DETAIL=$(cat)
else
    DETAIL=""
fi

# 构建完整的提交信息
COMMIT_MSG="$SUBJECT"

if [ -n "$DETAIL" ]; then
    COMMIT_MSG="$COMMIT_MSG

$DETAIL"
fi

# 添加签名
COMMIT_MSG="$COMMIT_MSG

🤖 Generated with [Claude Code](https://claude.ai/code)

Co-Authored-By: Claude <noreply@anthropic.com>"

# 添加所有变更
echo "📦 添加变更到暂存区..."
git add .

# 提交
echo "🚀 提交变更..."
echo "----------------------------------------"
echo "$COMMIT_MSG"
echo "----------------------------------------"

if git commit -m "$COMMIT_MSG"; then
    echo "✅ 提交成功!"
    
    # 询问是否推送到远程
    read -p "是否推送到远程仓库? (y/N): " -n 1 -r
    echo
    if [[ $REPLY =~ ^[Yy]$ ]]; then
        echo "📤 推送到远程仓库..."
        git push origin "$CURRENT_BRANCH"
        echo "✅ 推送成功!"
    fi
else
    echo "❌ 提交失败!"
    exit 1
fi