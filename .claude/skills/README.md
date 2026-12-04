# Project Skills Directory

This directory contains project-specific skills for the Browser GUI project.

## Global Skills (Available via ~/.claude/skills/)

The following skills are available globally (symlinked from opencode config at `~/.config/opencode/skills/`):

### HyperFrames Ecosystem
- **hyperframes** - Video creation with HTML rendered to video
- **hyperframes-cli** - HyperFrames CLI for scaffolding, rendering, publishing
- **hyperframes-registry** - 450+ ready-made blocks and components

### Media
- **media-use** - Get/make media for videos (music, images, voiceover, etc.)

### Game Development (82 skills in opencode config)
- Godot: 2d-movement, 3d-essentials, animation, audio, csharp, export, gdscript, multiplayer, nodes-scenes, physics, resources, shaders, signals-groups, tilemap, ui-control
- Unity: animation, build-pipeline, csharp-scripting, input-system, navmesh, physics, scriptableobjects, tilemap-2d
- Unreal: behavior-trees, blueprints, cpp-gameplay, enhanced-input, niagara, packaging
- Roblox: characters, datastores, luau, networking, physics, simulator-economy, studio-workflow, ui
- Phaser: arcade-physics, core
- PixiJS: rendering
- Three.js: gltf-loading, materials-lighting, scene-setup
- Other: love2d-core, ebitengine-game, bevy-ecs, pygame-core, defold-core
- AI/ML: ai-behavior-trees-utility-ai, game-ai, procedural-gen, physics-tuning, performance-optimization
- Creative: audio-design, create-game-assets, game-feel, game-ui-ux, dialogue-systems, camera-systems, input-systems, level-design, save-systems, visual-novel, puzzle, roguelike, rpg, platformer, survival-crafting, tower-defense, fps-shooter, card-game, shader-programming, game-jam
- Utility: manage-mcps, manage-skills, prototype-fast, router

## Project-Specific Skills

Add project-specific skills here as `.md` files or subdirectories.

### Creating a New Skill

Create a new skill by adding a markdown file or directory:

```
.claude/skills/
├── my-skill.md          # Simple skill as single file
└── my-skill/            # Complex skill as directory
    ├── skill.md         # Main skill definition
    └── scripts/         # Optional scripts
```

### Skill Format

See the [Claude Code skills documentation](https://docs.anthropic.com/claude-code/skills) for the full skill format.

---

## Usage

Skills in this directory are automatically available when working in this project. Global skills from `~/.claude/skills/` are also available.

To use a skill, reference it in your prompts or use the `/skill` command.