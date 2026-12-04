# Browser GUI Project - Claude Code Configuration

This project replicates the opencode configuration for use with Claude Code.

## Project Overview

A GUI browser project configured with Claude Code, replicating the opencode setup from `~/.config/opencode/`.

---

## MCP Servers Configuration

The following MCP servers are configured (replicated from opencode):

### Enabled Servers

1. **GitHub** - GitHub API operations
   - Command: `npx -y @fre4x/github`
   - Requires: `GITHUB_TOKEN` environment variable

2. **Playwright** - Browser automation
   - Command: `npx -y @playwright/mcp@latest --browser chromium`

3. **Fetch** - HTTP fetching
   - Command: `npx -y mcp-fetch-server`

4. **Filesystem** - File system access
   - Command: `npx -y @modelcontextprotocol/server-filesystem /home/a/projects/development/gui/browser`

5. **Memory** - Persistent memory
   - Command: `npx -y @modelcontextprotocol/server-memory`

6. **Docker** - Docker management
   - Command: `npx -y @hypnosis/docker-mcp-server`

7. **REA** - REA agent integration
   - Command: `/home/a/.nvm/versions/node/v24.20.0/bin/rea mcp`

8. **Context7** - Documentation lookup
   - Command: `npx -y @upstash/context7-mcp@latest`
   - Requires: `CONTEXT7_API_KEY` environment variable

9. **Godot** - Godot game engine
   - Command: `npx -y @coding-solo/godot-mcp`
   - Requires: `GODOT_PATH=/home/a/.local/bin/godot`

### Disabled Servers (available but not enabled)

- **PostgreSQL** - `npx -y @modelcontextprotocol/server-postgres` (needs `POSTGRES_CONNECTION_STRING`)
- **MySQL** - `npx -y @benborla29/mcp-server-mysql` (needs MySQL credentials)
- **Kubernetes** - `npx -y kubernetes-mcp-server`

---

## LSP Servers (Language Servers)

Configured for the following languages:

| Language | Server Command |
|----------|----------------|
| TypeScript/JavaScript | `npx -y typescript-language-server --stdio` |
| JSON | `npx -y vscode-json-language-server --stdio` |
| CSS/SCSS/Less | `npx -y vscode-css-language-server --stdio` |
| HTML/Vue/Svelte | `npx -y vscode-html-language-server --stdio` |
| TailwindCSS | `npx -y tailwindcss-language-server --stdio` |
| ESLint | `npx -y vscode-eslint-language-server --stdio` |
| Python | `npx -y pyright-langserver --stdio` |
| Go | `/home/a/go/bin/gopls` |
| Rust | `/home/a/.cargo/bin/rust-analyzer` |

---

## Skills (Available in ~/.claude/skills/)

The following skills are available globally (symlinked from opencode config):

### HyperFrames Ecosystem
- `hyperframes` - Video creation with HTML rendered to video
- `hyperframes-cli` - HyperFrames CLI for scaffolding, rendering, publishing
- `hyperframes-registry` - 450+ ready-made blocks and components

### Media
- `media-use` - Get/make media for videos (music, images, voiceover, etc.)

### Learned Skills (Project-specific)
- `learned/` - Auto-generated from session patterns

---

## Plugins (Replicated from opencode)

These would need to be installed separately for Claude Code:
- `superpowers` - From `git+https://github.com/obra/superpowers.git`
- `@dietrichgebert/ponytail`

---

## Environment Variables Required

Add these to your shell profile or `.env` file:

```bash
# GitHub MCP
export GITHUB_TOKEN="your_github_token"

# Context7 MCP
export CONTEXT7_API_KEY="your_context7_api_key"

# PostgreSQL (if enabling)
export POSTGRES_URL="your_postgres_connection_string"

# MySQL (if enabling)
export MYSQL_HOST="your_mysql_host"
export MYSQL_PORT="your_mysql_port"
export MYSQL_USER="your_mysql_user"
export MYSQL_PASSWORD="your_mysql_password"
export MYSQL_DATABASE="your_mysql_database"
```

---

## Project-Specific Settings

### Code Style
- TypeScript/JavaScript: ESLint + Prettier
- Python: pyright + black
- Go: gofmt + gopls
- Rust: rustfmt + rust-analyzer

### Testing
- Use project's native test runners
- Coverage target: 80%+

### Git Workflow
- Conventional commits
- Feature branches from main
- PR reviews required

---

## Quick Commands

```bash
# Start development
npm run dev

# Run tests
npm test

# Type check
npm run typecheck

# Lint
npm run lint

# Build
npm run build
```

---

## Notes

- This configuration replicates the opencode setup from `~/.config/opencode/`
- MCP servers are configured in Claude Code's settings (see `.claude/settings.json`)
- Skills are available globally via `~/.claude/skills/`
- Project-specific skills can be added to `.claude/skills/`