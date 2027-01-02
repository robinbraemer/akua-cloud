# You deploy

Upload, rehearse, and one single write that makes it count on every machine. And what happens when somebody pulls the plug in the middle.

`akua deploy` does several things, and for most of them nothing has changed yet. There is exactly one moment that counts, and it is one small write.

## Step by step

| | What happens | If it breaks right there |
| --- | --- | --- |
| **1. Pack** | Your machine builds the app and packs it | Nothing has left your machine |
| **2. Upload** | One machine of the cloud takes it and puts it into the storage. Nothing refers to it yet | A few unused files stay. The old version runs |
| **3.&nbsp;Rehearse** | That machine starts all apps the way they would run with the new one, where nobody sees it. The door has to answer once | You get the reason. The old version runs |
| **4. Note** | One write says: from now on this version counts | See below |
| **5. Switch** | Every machine reads what counts and starts it | It goes on with the old one and tries again |

**Step 4 has no middle.** Either the write is in the storage or it is not. If the machine dies before it, nothing has changed. If it dies right after, the new version counts, and the others find it when they look into the storage. They do that by themselves, about every half minute, and also as soon as another machine runs something else than they do.

So there is never anything to undo. A half finished deploy is simply one that did not happen.

**And if the line to your machine breaks while you wait?** Then you do not know which of the two it was. Deploy again. The same version twice does no harm.

## Two at the same time

You deploy the shop, and a colleague's agent deploys the chat, in the same second and on different machines. Each new version started fine next to the old one of the other. But does the new shop start next to the new chat? Nobody has seen that yet.

> Picture: Three steps. Two new versions are rehearsed at the same time, each next to what runs now. One is noted first, the other one is refused. The second is rehearsed once more, now together with the first, and then it counts too.

The write in step 4 therefore says: only if the list still looks the way it did at my rehearsal. The second one fails, goes back to step 3, and rehearses with both. We tried this with two apps that do not fit together. One went live every time, and the other one was refused with the reason.

## What your visitors notice

- **Other apps:** nothing. Their objects stay where they are, with everything in memory, and their lines to the browser stay open. In our test people loaded 6,028 pages during deploys, without an error.
- **This app, while a request runs:** it finishes with the old code. The next one gets the new code.
- **Objects of this app:** they start again with the new code as soon as they are done with what they are doing, after a minute at the latest. What was stored is there. What was only in a variable is gone. A browser with an open WebSocket should be able to connect again.
- **D1, KV and queues:** they still move with every deploy, also with one of another app. A query that is running can be repeated or interrupted. [Known limits](https://robinbraemer.github.io/akua-cloud/status.md#known-limits)

**For a moment both versions exist,** because not every machine switches in the same instant. So let the new code understand what the old code has stored. Add a column first, and remove the old one with a later deploy.

## What a rehearsal does not see

It loads your code and calls none of its functions. Otherwise a rehearsal could send real mail. [Why we rehearse first](https://robinbraemer.github.io/akua-cloud/decisions/rehearse.md). So it finds a typing mistake or a missing service, but not a wrong sum. To see it before others do, use [staging](https://robinbraemer.github.io/akua-cloud/build/staging.md).

It also happens on one machine only. A version that does not start on another one shows up there, and that machine keeps the old one.

The half minute in step 4 and the one minute for objects come from our code. We have not measured them.

To go back, deploy the old code. The data stays as it is: a deploy never touches it.
