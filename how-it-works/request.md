# Somebody opens a page

The way of one request, from the browser to the object and back, and what you see when a step breaks.

You type `akua open`, and your shop is in the browser. In between are five steps. None of them is a machine that everything has to go through.

> Picture: Three steps. The door finds the app by its name, on the machine you reached. The object may be on another machine, then the call goes across and comes back. The answer waits until a second machine has the write too.

## The way there and back

1. **On your machine.** `akua open` listens on `localhost:4400`. It has asked all machines it knows at once, and stays with the one that answered first.
2. **Across the network.** The connection goes to that machine, encrypted. The machine looks at your key and lets in only the owner.
3. **At the door.** The door is a small Worker of ours, and there is one on every machine. It takes the first part of the name, `shop` in `shop.localhost`, and passes the request to that app.
4. **In the app.** Your code runs on this machine. If it needs an object, the runtime knows where that is. On another machine? Then the call goes there and the result comes back. Your code looks the same in both cases.
5. **Back.** If something was written, the answer waits [until it is stored twice](https://robinbraemer.github.io/akua-cloud/how-it-works/app-object-data.md#one-order-step-by-step). Then it goes back the same way. Long answers come in pieces, as your app sends them.

A page that only reads waits for no other machine, unless its object lives there.

## If it breaks right there

| Where | What you see | What to do |
| --- | --- | --- |
| **1.** The machine you are connected to dies | What is loading stops. Your machine notices after about five seconds, and the next page goes to another one | Reload |
| **1.** No machine answers | `Kein Server antwortet` | Are they on? Does your machine have a network? |
| **2.** Your key is not the one of the owner | `Diese Cloud kennt dich nicht` | Use the machine, or the folder, that set up the cloud |
| **3.** No app has this name | A page with the apps that exist | Take one from the list |
| **3.** Another website calls your app | It is refused | Nothing. [This protects you](https://robinbraemer.github.io/akua-cloud/how-it-works/security.md#what-is-reachable) |
| **4.** Your code throws an error | Status 500 with the text of the error | [Look at the log](https://robinbraemer.github.io/akua-cloud/build/logs.md) |
| **4.** The object was on a machine that just died | The page takes about six seconds, then it is there | Nothing. [What happens in these seconds](https://robinbraemer.github.io/akua-cloud/how-it-works/failure.md) |
| **5.** The answer gets lost | An error, although the order counts | [Give every order a number](https://robinbraemer.github.io/akua-cloud/how-it-works/failure.md#the-answer-got-lost) |

The program still speaks German. [Every message and its meaning](https://robinbraemer.github.io/akua-cloud/reference/troubleshooting.md)

## Why it is built like this

**No single door.** If one machine did the sorting for all, its failure would be everybody's failure. So every machine can do every step.

**The door knows nothing.** It has a list of names and no opinion. It asks no other program who you are, so there is nothing in the way that could be slow or broken. [Apps never wait for the control plane](https://robinbraemer.github.io/akua-cloud/decisions/never-wait.md)

**The app is not moved to the object.** Your code runs where the request arrives, and only the call travels. If one page needs ten objects on another machine, that is ten trips. Put what belongs together into one object.

## What is missing

Only the owner can open apps today, and only through `akua open`. Visitors from outside, with your own domain and a rule for who may enter, are [planned](https://robinbraemer.github.io/akua-cloud/status.md#roadmap).
