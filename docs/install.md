# Install Burrow

Download the [Burrow 2.0.0 release](https://github.com/bunny-holes/burrow/releases/tag/v2.0.0)
for Apple silicon Macs or Windows x64. Linux is not supported yet.

Use the same version on both computers and connect them to the same network. To keep pairings
from an older debug build, follow the [migration steps](../CHANGELOG.md) before the first run.
Sharing starts automatically. Before [pairing](pairing.md), check which computers should
receive [what you copy](clipboard.md).

The first preview (`2.0.0-next.1`) has no updater. Install a release with
[automatic updates](settings.md) manually once. On macOS keep the name `Burrow.app` in a folder where you
can replace it. The update signature is separate from Apple's app signing and notarization.

## Verify your download

Get the Mac ZIP and `sums.txt` from the same release. Windows instructions follow below.
Run this in the download folder. The example uses 2.0.0.

```sh
shasum -a 256 burrow-2.0.0-macos-arm64.zip
```

Compare the result with the SHA-256 value beside that exact filename in `sums.txt`.
Stop if they differ. If no package is listed, [build from source](build.md).

## macOS on Apple silicon

Unzip the verified ZIP, move Burrow.app to Applications and open it. This release is signed
ad hoc, without Developer ID signing or Apple notarization. If macOS cannot verify the developer,
follow [Apple's first-launch guidance](https://support.apple.com/en-us/102445).
Only if you trust the source and verified the file, go to **System Settings → Privacy & Security**
after the first attempt, choose **Open Anyway** and confirm.

Allow **Accessibility** and **Input Monitoring** for **Burrow** when prompted to share the keyboard
and mouse.

## After you update Burrow

**Each time you update Burrow, macOS may ask you to turn on Accessibility and
Input Monitoring again.** macOS ties both permissions to the signature, and an ad hoc signature changes
with every build. Until both are on, the computers connect and the clipboard works, but the pointer
does not cross.

The switches can look on and still belong to the old build. If the pointer does not cross, open
**System Settings → Privacy & Security → Accessibility**, select **Burrow** and remove it with **−**.
Then add Burrow.app from Applications with **+** and turn it on. Do the same under **Input Monitoring**.
If macOS asks for it, quit and reopen Burrow.

## Try 2.0 from source

[Build the same revision](build.md) of `main` on both computers. On macOS, use [`cargo xtask dev`](build.md)
to keep one signed `/Applications/Burrow.app`. On Windows, install the service first as described below.
Linux is not supported yet. The source builds there, but nobody has used it on a real Linux computer.

## Windows service

On Windows, `burrow` opens only the window. Burrow's core runs in the service **Burrow**, as SYSTEM, in the session
shown on the computer's own screen. Input from the other computers therefore reaches that screen even while you are
signed in over Remote Desktop, and it reaches the lock screen, the sign-in screen and elevation prompts too.

For Windows x64, download the EXE and `sums.txt` from the same release. Open PowerShell with **Run as administrator**,
change to the download folder and substitute your exact filename below. Only proceed with
installation if the digest matches the line for that file. The EXE is not Authenticode signed.

```powershell
$program = ".\burrow-2.0.0-windows-x64.exe"
Get-FileHash -Algorithm SHA256 $program
```

```powershell
& $program service install | Out-String
```

Open `burrow` in a new terminal. When automatic updates are on, the installed core checks GitHub and
restarts the service after a verified replacement. An open desk restarts under the signed-in account.
The service keeps its firewall and secure desktop choices. The downloaded EXE can be removed once installation succeeds.

To build from source instead, use an administrator terminal in the repository:

```powershell
cargo xtask desktop --install
```

It runs `burrow service install` from the new build. That removes Burrow 1.x and any other service named Burrow, copies
the program to `C:\Program Files\Burrow\burrow.exe`, adds the inbound firewall rule **Burrow** for it, registers the
service (automatic start, LocalSystem, restarted when it fails) and starts it. Beside it goes `burrow.com`, the same
program for a terminal, which waits for it and shows what it says. The folder goes on the system's `Path`, so `burrow` is
found in every terminal opened from then on. Run the command again to put a newer build in place.

The firewall rule lets the other computers in on UDP 24800–24809, and on 5353, where Burrow hears who is nearby. A new
rule is for private and domain networks. Windows takes a network for public until you say otherwise, often the one at
home too, and on such a network the others cannot reach this computer. The command says so when that is the case. Mark
the network as private in **Settings › Network & internet**, or let public ones in:

```powershell
burrow service install --networks all
```

- `--networks private` leaves public networks out again.
- `--allow-from 192.168.0.0/24,100.64.0.7` lets in only these addresses and subnets, and `--allow-from anyone` all again.
  `LocalSubnet` stands for the networks this computer is on. Computers you reach over Tailscale are not on those: add
  `100.64.0.0/10` for them, or they cannot reach this one.

What you leave out stays as it is, also when you narrowed the rule in Windows' own firewall settings. A rule made by an
earlier build is open on every network and stays so until you say `--networks private`.

A paired computer can also approve an elevation prompt here, or sign in, while nobody is at this one. To leave the lock
screen, the sign-in screen and elevation prompts to whoever is at this computer:

```powershell
burrow service install --secure-desktop off
```

`--secure-desktop on` opens them again, and installing a newer build keeps what you chose. The rest of the screen works as
before, elevated windows included. It covers elevation prompts only while Windows dims the desktop for them, as it does
unless you turned that off in **Change User Account Control settings**. With this computer chosen on the desk, the window
says how it is.

Open the desk with `burrow` in a new terminal, or with `C:\Program Files\Burrow\burrow.exe` from Explorer. Both are the
build the service runs. Whoever is signed in to the computer can open it, at its screen or over Remote Desktop, one
window at a time. Opening it again brings your window forward. A window that is open
when a Remote Desktop connection starts or ends stays: for some seconds it shows every computer offline, while the
service starts the core for the session now on the screen. When there is no desk to show, as when the service is not
running, a window says why.

Over Remote Desktop you set Burrow up, but the pointer and keys from the other computers still go to the computer's own
screen, not into the Remote Desktop window. With nobody signed in there is no window, but input from the other computers
still reaches the sign-in screen, unless you turned that off.

- `burrow service status` says whether the service runs, which program it runs, which session is on the screen, who can
  use the lock screen, and whom the firewall lets in.
- `burrow service uninstall` stops and removes the service, its firewall rule, its programs and their place on the
  `Path`. This computer's
  identity and desk stay in `%ProgramData%\io.github.bunny-holes.burrow` (see [Settings](settings.md)).
