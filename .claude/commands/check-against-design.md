---
allowed-tools: Read, Write, Edit, Bash(git status:*), Bash(git diff:*), Bash(git show:*), Bash(grep:*), Bash(sed:*)
description: Following implementation of a change, check what;s been created against the original design
argument-hint: [design-filename-or-path] [base-branch]
---

Following implementation of a change, check what's been created against the original design: `$ARGUMENTS`

## Instructions

Please look at this set of changes or PR that you have created (including any unstaged and staged changes, vs the base branch), and now compare it to the initial design given for it (provided as an argument)

The base branch may have been given as an argument, otherwise ask the user to specify the base branch (don't assume it is main, even though that is most likely). Or the user may provide the current branch name as the base branch, in which case compared the unstaged and staged changes vs the current branch.

## Things to check

Does it match, have the instructions been followed?

It's fine if there is additional fixes/refactoring/evoluion in the code vs the design, we are interested in any areas of the plan not implemented or instructions not followed
