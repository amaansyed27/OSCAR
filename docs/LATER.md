# For later

Ideas parked on purpose. Not scheduled, not promised.

## Per-key API proxy

Route each provider key through its own proxy (key 1 → proxy 1, key 2 → proxy 2), so several keys for one provider can be used side by side.

- The owner will build this themselves once OSCAR is complete.
- Until then, OSCAR is tested with key rotation (`rotate_keys`) off, one key at a time.
- Check each provider's terms first: Groq's and OpenRouter's forbid pooling several accounts to get around limits.

## Generated UI (like ChatGPT's "intelligent UI")

Seen in ChatGPT on GPT-6 (Nov 2026):

- **The reply is not Markdown.** It is a JSX-like program the model writes, called DIL.
- **It has layout tags,** for example text, title, box and svg.
- **It uses registered components,** for example action buttons, citations and product or flight cards.
- **It can keep state and call tools.**
- **It is compiled into a sandboxed runtime.**

Older models don't produce it: it is trained into the model.

An OSCAR version, if we do it:

- **A small tag set that OSCAR owns,** with layout tags plus the existing widgets as components, and an action that runs a tool through the permission system.
- **Parsed into a tree, never executed,** and rendered with the theme tokens, so it works in dark and light.
- **It starts as a block inside a Markdown reply,** not the whole reply.
- **First, a few throttled runs on the free models** to see how well they write it. Keep the tag set small if they are sloppy.
