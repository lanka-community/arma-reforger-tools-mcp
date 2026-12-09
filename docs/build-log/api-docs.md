# Build log: api-docs

## api_search (#5)

- Ported `api_search` from the old `src/tools/api-search.ts` and `searchClasses` and `searchMethods` in `src/index/search-engine.ts`. The old tests stay: a full class name comes first, and the typos "ScriptCompnent" and "GetPositon" still find `ScriptComponent` and `GetPosition`. The data is the `classes.jsonl` from #25, not a trimmed copy of the old JSON.
- Same ranking of names as before: full name, then start of name, then part of name. A full class name now gives the class page with the whole inheritance chain, and the other matches come as a short list with a note that says how to narrow it. Each word of the query is one name, so "PlayerLimit MaxPlayers" finds both. The old code searched the whole text as one name and found nothing.
- Not ported: enum and property search, the tree format, inherited members, related classes, and matches in class descriptions. The ticket asks only for class and method names. The typo fallback keeps the edit distance of 2 but drops the trigram match, which listed names that only look a little alike.
- A test set of 12 searches that Claude sent to the old server finds the expected class or method in the first 10 results.
