# Keep a copy

There is no backup command yet.

## A cloud on one Mac

All of it is one folder. Stop the cloud, copy the folder, start again:

```sh
akua down
cp -Rp ~/.config/akua-cloud ~/akua-cloud-copy
akua up
```

Copy only while it is off. A copy taken while it runs may be broken.

To go back, put the copy in the **same place**. The settings inside name the full path, so it does not work anywhere else:

```sh
akua down
mv ~/.config/akua-cloud ~/akua-cloud-old
cp -Rp ~/akua-cloud-copy ~/.config/akua-cloud
akua up
```

The copy holds your key and all data, readable for whoever has it.

## A cloud of several machines

- **Your key.** Copy `key` from the folder in `AKUA_HOME` on the machine you type on. It is the only thing that may command your cloud. If you lose it, there is no second way in yet.
- **Your data** is in the bucket. Turn on versioning at your provider if it has it. We have not tried yet to restore a cloud from a copied bucket.
