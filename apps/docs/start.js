// Everything is served from this site: no fonts, telemetry or proxy from third parties.
const local = ["localhost", "127.0.0.1"].includes(location.hostname);
Scalar.createApiReference("#api", { url: "/openapi.json", servers: [{ url: local ? "http://localhost:8080/v1" : `https://api.${location.host}/v1` }], showDeveloperTools: "never", withDefaultFonts: false, telemetry: false, proxyUrl: "", hideClientButton: true, agent: { disabled: true }, mcp: { disabled: true } });
