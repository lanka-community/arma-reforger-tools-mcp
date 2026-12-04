# wiki_read accepts the page and Section names that Claude writes

`wiki_read` finds a page or a Section also when Claude writes the name in a different form from the Knowledge base. A wrong name costs a second call, so the Tool accepts every form that names only one page or one Section:

- **Underscores.** A title in a wiki URL has underscores for spaces: `Arma_Reforger:Server_Config`. An underscore counts as a space, so a title copied from a URL works.
- **The namespace.** Claude often leaves out the `Arma Reforger:` namespace. When no title matches, the closest titles are scored with and without the namespace, and the better score counts.
- **Capital letters.** Titles and Section paths match without regard to capital letters. So two Section paths that differ only in capital letters are one path, and they do not make a name ambiguous.
- **A repeated path.** Some pages have the same heading path twice. For example, World Editor has the heading `Viewport` two times. The answer gives every Section with that path, because each one holds a part of the text that Claude asked for.

## Consequences

- A heading name that ends more than one different path stays an error. The error lists the full paths, so Claude can choose one in the next call.
