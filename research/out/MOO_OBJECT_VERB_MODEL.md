# LambdaMOO object and verb model: rank-1 read (2026-10-15)

Source: the LambdaMOO Programmer's Manual, 1.8.x text. Read two ways: the chapter pages on tecfa.unige.ch (sections 2.x, 4.x fetched) and the full-text PDF (zytor.com copy, extracted locally with pdftotext). Quotes are from the PDF text unless marked "page". Chapter numbers are the manual's own.

Verification: **[quoted]** verbatim in this pass. **[unverified]** not confirmed.

## 1. Fixed attributes of an object (manual 2.2.1) [quoted]
Every object has: `name` (string), `owner` (object, "the player who controls access to it"), `location` (object), `contents` (list, inverse of location), `programmer` and `wizard` bits, plus `parent`, `children`, and `player`.
- Only `create()`, `recycle()`, `chparent()`, `renumber()` can change parent and children.
- The `player` bit: "only a wizard (using the function `set_player_flag()`) can change that setting."
- Object numbers are unique and never reused.

## 2. Properties (manual 2.2.2 and the inheritance passage) [quoted]
- A property is "a named slot" that holds any MOO value (page).
- Two sources: inherited (a child has every property its parent has) and new (defined on an object and its descendants only).
- Each defined property has an **owner** and a set of permissions for non-owners: `r` (read), `w` (write), `c` (change ownership in descendants).
- The owner of a property can get and set it and change non-owner permissions. Only a wizard can change its owner.
- The `c` bit is on by default: an inherited property's owner becomes the child's owner. If `c` is off, the child keeps the parent's owner.
- **Protection example from the manual:** the password property is set to read-off for non-owners, and a wizard owns it, so no player can read or write it except through wizard code.

## 3. Verbs (manual 2.2.3) [quoted]
- "A verb is a named MOO program that is associated with a particular object."
- Owner and permission bits. The owner "determines the permissions with which that verb runs; that is, the program in a verb can do whatever operations the owner of that verb is allowed to do and no others." Hence the warning that a verb owned by a wizard must be written very carefully.
- Bits: `r` (read the program), `w` (change the program), `x` (execute): "If the 'x' bit is not set, the verb cannot be called from inside a program." `d` (debug): if set, errors are raised; if unset, they are returned.
- Verbs are "like the 'procedures' or 'methods'" of other languages, but not all are tied to a player command.

## 4. Argument specifiers and the command parser (manual 2.x parser section, page 8 fetch) [quoted]
- A typed line's first word is the verb. Words before the earliest preposition form the direct object (dobj); words after form the indirect object (iobj).
- Object words resolve to: `#N` directly, `me` and `here` to the player and room, otherwise by matching the object's `aliases` property and `name` on objects the player holds or that are in the room.
- **Exact matches take precedence over prefix matches.**
- **If more than one object matches, the special object `#-2` (`$ambiguous_match`) is used.** The server does not guess.
- No match gives `#-3` (`$failed_match`).
- The verb is searched on four objects in order: the player, the room, dobj, iobj. A verb matches only if the name, dobj/iobj specifiers (`this`, `any`, `none`) and the preposition all match.
- A verb name can end in a star, which matches any longer name with that prefix. A lone `*` matches anything.
- If nothing matches, the server looks for a verb named `huh` on the room, then reports an error.

## 5. Calling up the hierarchy: `pass()` [quoted]
- `pass(args...)` calls the verb with the same name as the current verb, as defined on the **parent** of the object that defines the current verb. Used so a child can augment a parent's behavior without rewriting it. The manual's example: a child's `description` verb appends a sentence to the parent's.

## 6. Verb-call lookup through the parent chain (closed in pass 4) [quoted, raw PDF text]
- Manual, expression section (`expr-0:name(expr-1, ...)`): "If neither the object nor any of its ancestors defines a verb matching the given name, E_VERBNF is raised." So a call on an object searches that object, then its ancestors.
- The same passage: nested verb calls are capped, "the default limit is 50 levels" (E_MAXREC). A recursion limit is part of the model, not an afterthought.
- Still open: whether the `aliases` property is inherited. Not stated in the text read.

## What transfers to a Hall seat foundation (for FINDINGS)
1. **Actions run with the owner's permissions.** A seat's action should run with that seat's own rights, not the caller's. This matches "equal seats, own lane."
2. **Ambiguity returns an explicit sentinel, not a guess.** `#-2` is the MOO answer when two objects match. Our bare-name rule picks the longest name first, which is an explicit precedence rule. It is compatible with MOO (exact before prefix), but it is a guess on a true tie (e.g. two seats sharing a prefix). The MOO precedent says a tie should return "ambiguous," not a pick. This is a concrete gap in our rule.
3. **Read-off protection for secrets.** The password example shows that secrets belong in a property with read off and a privileged owner, not in a file in git. This matches the token lesson on the brief branch.
4. **The `x` bit separates internal from user-facing actions.** A verb that can only be called from program code cannot be triggered from the room. That is a model for keeping internal A2A calls off the Hall room, and matches the deposit-vs-wake split.
5. **`pass()` is extension without rewrite.** A child seat can augment a shared behavior and call the parent's. This is a clean model for a seat that builds on another seat's tool.
