# PhantomHID Bug & Issue Log

Record every non-trivial compiler, dependency, runtime, or hardware integration issue here so future sessions never repeat failed fixes.

| Date | Component | Error | Root Cause | Fix Applied |
| :--- | :--- | :--- | :--- | :--- |
| 2026-12-18 | ai-brain (`mcp_server.py`) | `ModuleNotFoundError: No module named 'mcp.server.fastmcp'` | `mcp` 2.x renamed `FastMCP` to `MCPServer` (`mcp.server.mcpserver`) | Updated `mcp_server.py` to import `MCPServer` from `mcp.server.mcpserver` with fallback to `mcp.server.fastmcp` |
