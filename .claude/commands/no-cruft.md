---
allowed-tools: Read, Write, Edit, Bash(pytest:*), Bash(./lfc.sh:*), Bash(git status:*), Bash(git diff:*), Bash(git show:*)
description: Remove redundant comments and make the code more self-documenting
argument-hint: [component-path]
---

Remove redundant comments and make the code more self-documenting: `$ARGUMENTS`

## Instructions

Please remove any redundant comment cruft from your edits/additions as per AGENTS.md instructions. Namely:

- Write self-documenting code, well named vars/functions and sub-functions for encapsulation. Remember SRP and DRY!
- Docstrings are good, and important comments (saying something the code can't) can be useful, but do not add redundant inline comments that repeat what the code says - they are pointless noise.

So, for each single line comment:

1. if it is redundant, and reading the code already says what it says, then simply remove it
2. if it can be trivially made redundant through improving variable or subfunction names then do that, and remove the comment
3. but if it gives an important 'why' that the code does not already say, consider making the thing it refers to into a subfunction with a meaningful/self-documenting name (where that meaningful name either removes the need for the comment altogether, or becomes the docstring for the new subfunction).
4. if none of trhe above apply and the single line comment is needed then fine to keep it, but this should be rare. And if doing this, make it as concise as possible
