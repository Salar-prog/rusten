# Opencode to Claude Code Configuration Replication

This document summarizes the replication of the opencode configuration from `~/.config/opencode/` to this project's Claude Code configuration.

## Source Configuration

**Original location**: `~/.config/opencode/`
- `opencode.jsonc` - Main config (plugins, MCP servers, LSP servers)
- `cli.json` - CLI/UI settings
- `service.json` - Auth
- `skills/` - 82 installed skills

## Replicated Files

### 1. `.claude/settings.json` (Project settings - committed)
- **MCP Servers**: 10 enabled, 3 disabled (matching opencode)
- **Hooks**: Pre/post tool use hooks
- **Permissions**: Allow/deny lists for tools
- **Environment**: NODE_ENV=development

### 2. `.claude/settings.local.json` (User settings - gitignored)
- Identical to settings.json for local overrides
- Not committed to git

### 3. `CLAUDE.md` (Project documentation)
- Complete documentation of replicated configuration
- MCP server details with commands
- LSP server configurations
- Skills overview
- Environment variables needed

### 4. `.env.example` (Environment template)
- Documents all required environment variables
- Placeholder values for secrets

### 5. `package.json` (Project metadata)
- Scripts for MCP installation and management
- Dev dependencies for all MCP servers and LSP servers

### 6. `.gitignore` (Git ignore rules)
- Standard Node.js ignores
- Environment files
- IDE files
- Build outputs

### 7. `.claude/skills/README.md` (Skills documentation)
- Lists all 82 global skills available via `~/.claude/skills/`
- Documents HyperFrames, Media, and Game Dev skills
- Instructions for adding project-specific skills

## MCP Server Mapping

| Opencode Server | Claude Code Config | Status |
|-----------------|-------------------|--------|
| github | `.claude/settings.json` | ✅ Enabled |
| playwright | `.claude/settings.json` | ✅ Enabled |
| fetch | `.claude/settings.json` | ✅ Enabled |
| filesystem | `.claude/settings.json` | ✅ Enabled (project-scoped) |
| memory | `.claude/settings.json` | ✅ Enabled |
| docker | `.claude/settings.json` | ✅ Enabled |
| rea | `.claude/settings.json` | ✅ Enabled |
| context7 | `.claude/settings.json` | ✅ Enabled |
| godot | `.claude/settings.json` | ✅ Enabled |
| postgres | `.claude/settings.json` | ❌ Disabled |
| mysql | `.claude/settings.json` | ❌ Disabled |
| kubernetes | `.claude/settings.json` | ❌ Disabled |

## LSP Server Mapping

All 9 LSP servers from opencode are documented in `CLAUDE.md`:
- TypeScript, JSON, CSS, HTML, TailwindCSS, ESLint, Python, Go, Rust

## Skills Mapping

| Opencode Skills | Claude Code Equivalent |
|-----------------|------------------------|
| `~/.config/opencode/skills/` (82 skills) | Available via `~/.claude/skills/` (symlinks) |
| HyperFrames (3 skills) | `~/.claude/skills/hyperframes*` |
| Media (1 skill) | `~/.claude/skills/media-use` |
| Game Dev (78 skills) | Documented in `.claude/skills/README.md` |

## Key Differences

| Aspect | Opencode | Claude Code |
|--------|----------|-------------|
| Config format | JSONC | JSON |
| Config location | `~/.config/opencode/opencode.jsonc` | `.claude/settings.json` + `.claude/settings.local.json` |
| Skills | `~/.config/opencode/skills/` | `~/.claude/skills/` + `.claude/skills/` |
| CLI settings | `cli.json` | Part of settings.json |
| Plugins | Array in config | Not directly supported (use MCP/tools) |

## Setup Instructions

1. **Install dependencies**:
   ```bash
   npm install
   ```

2. **Configure environment**:
   ```bash
   cp .env.example .env
   # Edit .env with your actual tokens
   ```

3. **Verify MCP servers**:
   ```bash
   claude mcp list
   ```

4. **Check skills**:
   ```bash
   ls -la .claude/skills/
   ls -la ~/.claude/skills/
   ```

## Notes

- The `filesystem` MCP server is scoped to this project directory (`/home/a/projects/development/gui/browser`)
- Global skills from opencode are available via symlinks in `~/.claude/skills/`
- Project-specific skills can be added to `.claude/skills/`
- Settings in `.claude/settings.local.json` override `.claude/settings.json` and are not committed