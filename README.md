# Glide 2.0.0 with Tick 1.1.0

Linux x86-64, glibc, Wayland and OpenGL. The compiler version is unchanged.
Install librsvg and a C compiler. Comfortaa is optional.

[Download the verified SDK](https://raw.githubusercontent.com/mozyk96/tick/glide-2.0-linux-x86_64/Tick-1.1.0-Glide-2.0.0-Linux-x86_64.tar.gz)
and SHA256SUMS in the same directory.

```sh
sha256sum -c SHA256SUMS
tar -xzf Tick-1.1.0-Glide-2.0.0-Linux-x86_64.tar.gz
./Tick-Setup/setup-gui.sh
```

Keep graphics selected. Use the existing Tick prefix to upgrade in place.
Open a new terminal and run `glide --version` followed by `glide demo`.
The demo previews local controls and leaves system settings untouched.

![Dock preview rendered by Glide](Dock.png)
