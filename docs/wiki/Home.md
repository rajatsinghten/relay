# Relay wiki

Relay lets you work on another computer from the terminal or coding agent you already have open. For example, you can ask your agent on a Mac to run a failing Windows test and see the output in the same chat.

**[Run your first command from a Mac on a Windows PC](Getting-started.md)**

Install Relay on both computers. Choose **Serve** on the computer that will run the command (the *receiver*). Choose **Connect** on the computer you’re working from (the *controller*). Pairing with a code lets you skip SSH setup.

## What would you like to do?

| Goal | Guide |
| --- | --- |
| Pick a network, reconnect or stop access | [Connection options](Connection-options.md) |
| Ask my agent to run a command | [Coding agents](Coding-agents.md) |
| Copy a file, run a script or sync changes | [Files and scripts](Files-and-scripts.md) |
| Keep a shell or build running and come back later | [Terminals and jobs](Terminals-and-jobs.md) |

## Go deeper

- [SSH and services](SSH-and-services.md) covers existing SSH logins and automatic startup.
- [Technical implementation](Architecture.md) follows one test from the agent to Windows and back.
- [Development](Development.md) explains how to build and test Relay itself.

[Downloads](https://github.com/rajatsinghten/relay/releases) · [Security](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) · [Source code](https://github.com/rajatsinghten/relay)
