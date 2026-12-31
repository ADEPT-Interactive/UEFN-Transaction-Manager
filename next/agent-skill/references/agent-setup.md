# Connect one client

Ask the creator to open the exact .uefnproject in UTM, choose Agent access and enable access. Use the displayed project URL from that running window. Copy only the UTM entry into the client's user-selected MCP configuration and preserve every other entry. Reload that client if required. Installing this guide and enabling access are independent actions.

- Use the project-specific Streamable HTTP URL on 127.0.0.1. The legacy /mcp URL follows the listening port. A reused port can lead to a different project.
- Use ordinary MCP session handling. Do not request a web cookie, editor secret, user token or external listener.
- Confirm this client sees the UTM tools, then call `get_project_context`. A port check alone cannot establish access. Stopping access revokes running sessions.
- If disconnected during a change, request the latest context and snapshot and compare the expected effect before doing anything else. Never blindly retry a write.

The standalone `utm mcp` command inspects a preselected file over stdio. It has a different tool list and cannot authorize desktop mutations.
