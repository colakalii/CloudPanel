<p align="center">
  <img src="docs/images/logo.png" width="104" height="104" alt="CloudPanel headphones and equalizer logo">
</p>

<h1 align="center">CloudPanel 2.1</h1>

<p align="center">
  <strong>Audio controls for the wired HyperX Cloud III</strong><br>
  Windows x64 &nbsp;·&nbsp; Rust &nbsp;·&nbsp; Türkçe / English / Deutsch
</p>

<p align="center">
  <a href="https://github.com/colakalii/CloudPanel/releases/latest/download/CloudPanel.exe"><strong>Download CloudPanel.exe</strong></a>
  &nbsp; · &nbsp; <a href="https://github.com/colakalii/CloudPanel/releases/latest">Release files &amp; checksums</a>
  &nbsp; · &nbsp; <a href="#getting-started">Setup guide</a>
</p>

![CloudPanel equalizer with the MW4 preset, eight-channel soundstage, width, distance and balance controls](docs/images/equalizer.png)

Choose a game preset, adjust the ten EQ bands and set the width and distance of the virtual speakers. Save the mix for a game or switch profiles from the system tray.

## Explore the panel

Select a screenshot to view it at full size.

<table>
<tr>
<td width="50%" valign="top">
<strong>Audio engine</strong><br>
<p>Adjust directional audio, highlight footsteps or limit loud peaks.</p>
<a href="docs/images/engine.png"><img src="docs/images/engine.png" alt="HRTF, footstep boost, night mode, deep bass and limiter settings"></a>
</td>
<td width="50%" valign="top">
<strong>Games &amp; profiles</strong><br>
<p>Assign a mix to each game and restore your previous profile on exit.</p>
<a href="docs/images/profiles.png"><img src="docs/images/profiles.png" alt="Automatic profile switching, CS2 recommendations and profile export"></a>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<strong>Live analysis</strong><br>
<p>Follow the frequency spectrum and compare all eight input channels. This example uses a synthetic test signal.</p>
<a href="docs/images/analysis.png"><img src="docs/images/analysis.png" alt="FFT spectrum and 7.1 channel levels for a synthetic signal"></a>
</td>
<td width="50%" valign="top">
<strong>Microphone &amp; chat</strong><br>
<p>Monitor your voice, adjust CloudVoice noise reduction and set game and Discord levels independently.</p>
<a href="docs/images/microphone.png"><img src="docs/images/microphone.png" alt="Microphone input, noise gate, compressor, monitoring and game and chat volume controls"></a>
</td>
</tr>
</table>

## Language

Choose **Türkçe**, **English** or **Deutsch** in the top-right menu. The choice takes effect immediately and is saved for your Windows account.

- **Türkçe** — Sağ üstteki dil menüsünü veya Kişiselleştir → Dil bölümünü kullan. Tercihin sonraki açılışta korunur.
- **Deutsch** — Die Sprache lässt sich oben rechts oder unter Anpassen → Sprache ändern. Die Einstellung bleibt gespeichert.

<details>
<summary><strong>View language, theme and shortcut settings</strong></summary>

![Customize screen with three languages, four accent colors, tray startup and global shortcuts](docs/images/customize.png)

</details>


## Getting started

CloudPanel is an independent project. HyperX and HP do not maintain or endorse it.

1. Connect the wired headset with its USB adapter. Download CloudPanel.exe to a permanent folder and run it. Windows x64 is required. The executable is unsigned.
2. Choose a profile and select **Apply**. The EQ requires Equalizer APO configured on the physical Cloud III playback endpoint. CloudPanel writes CloudIII-Panel.txt in the Equalizer APO configuration directory and adds an include when needed. Back up any existing custom configuration first.
3. For multichannel playback, the official HyperX Virtual Audio Device must already expose **NGENUITY - 8 Channel Spatial**. Enable 7.1 routing in CloudPanel and select that endpoint for game output. The Rust audio engine mixes eight channels to the physical stereo headset at 48 kHz. Avoid running another mixer on the same route. Select the physical headset again when stopping routing.
4. Closing the window normally hides it in the system tray. Right-click the icon for profiles, the mini panel or Exit. The 7.1 worker runs independently. Turn it off in the main window before removing the executable.
5. Optional startup and game detection are under Customize and Games & profiles. Local settings live in %LOCALAPPDATA%\CloudIII-Panel. No account is required.

## Controls

- Ten-band EQ, gain, balance, crossfeed, parametric HRTF, footstep emphasis, night mode, bass and linked limiting. Virtual height is a filter setting. It does not read game object positions.
- CS2, Escape from Tarkov and Modern Warfare 4 presets. Automatic detection can restore the previous settings after a game exits. The shared cod.exe process may trigger the MW4 preset for other titles. The recommendations are starting points.
- Optional global shortcuts use Ctrl + Alt + F9 and F10 for profiles, F11 for playback effects. FFT and channel meters pause when hidden.
- Microphone monitoring and routing are off at startup. When enabled they continue in the tray. Exit the panel to stop them. The app does not record microphone audio to disk.

## Optional microphone filter

The official HyperX driver must expose both **NGENUITY - Microphone Mix** and **NGENUITY - Microphone**. Enable microphone routing in the panel and select **NGENUITY - Microphone** as the recording device in your game or chat app. Use the physical microphone if routing is off.

CloudVoice.dll is a separate x64 audio plug-in for Equalizer APO. It filters noise after the HyperX virtual microphone in shared mode. It uses a 256-sample window (5.33 ms at 48 kHz). Quiet sounds can be attenuated. Exclusive or raw streams may bypass system effects.

To configure CloudVoice, select only the virtual microphone for capture processing in Equalizer APO Device Selector. Copy the DLL to the EqualizerAPO VSTPlugins directory. In the configuration directory, create CloudIII-Voice.txt with Windows CRLF line endings and a trailing newline. Substitute the local capture endpoint GUID including braces. Use the device selector in the configuration editor to identify it.

~~~text
Device: {YOUR-VIRTUAL-MICROPHONE-GUID}
VSTPlugin: Library CloudVoice.dll
Device: all
~~~

Add a separate line containing **Include: CloudIII-Voice.txt** to config.txt. Do not apply the filter to all devices. CloudPanel can toggle this file when it matches the template. The EXE does not install drivers, Equalizer APO, this plug-in, or proprietary NGENUITY software.

## USB recovery

The optional elevated startup task is for a wired Cloud III with USB VID 03F0 and PID 089D. Install it only while the headset is working on a dedicated port. It records the parent hub and port locally. When a USB descriptor failure with Code 43 occurs on that port, Windows cannot confirm the identity of the failed device. The task can power-cycle that port and request a device restart. Remove the recovery task from settings before reusing the port for other hardware.

## Build from source

Use Rust stable for x86_64-pc-windows-msvc with Visual Studio C++ Build Tools and the Windows SDK. Run these commands from the source directory in PowerShell.

~~~powershell
cargo test --release --locked
cargo build --release --locked
rustc --edition 2021 -O --crate-type cdylib -C panic=abort -C strip=symbols src/cleanvoice.rs -o target/release/CloudVoice.dll
rustc --edition 2021 -O --test src/cleanvoice.rs -o target/release/voice-tests.exe
./target/release/voice-tests.exe
~~~

The build embeds the optional USB helper in CloudPanel.exe. Ignored tests require specific hardware or installed audio components and may send test tones through the virtual microphone. Run those only outside calls. Test coverage on other Windows versions, language packs and hardware revisions is limited. Device discovery requires a unique match. Restart CloudPanel after a driver reinstall.

See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependency licenses.
