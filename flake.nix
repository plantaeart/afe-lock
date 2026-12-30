{
  description = "afe-lock: blocks distracting apps on Linux, Windows and Android";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  # nixpkgs' rustc lags behind what GPUI needs (it targets the latest stable).
  inputs.rust-overlay = {
    url = "github:oxalica/rust-overlay";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
        # Using the dev shell accepts the Android SDK licence.
        config = {
          android_sdk.accept_license = true;
          allowUnfree = true;
        };
      };

      rust = targets: pkgs.rust-bin.stable.latest.default.override {
        extensions = [ "rust-src" "rust-analyzer" ];
        inherit targets;
      };

      android = pkgs.androidenv.composeAndroidPackages {
        # 37 is what Tauri's template targets; 36 is what its GPUI plugin compiles against.
        platformVersions = [ "36" "37.0" ];
        buildToolsVersions = [ "36.0.0" ];
        includeNDK = true;
      };
      androidHome = "${android.androidsdk}/libexec/android-sdk";

      # The same with a virtual phone, a few GB: only the emulator shell downloads it.
      emulated = pkgs.androidenv.composeAndroidPackages {
        platformVersions = [ "36" ];
        buildToolsVersions = [ "36.0.0" ];
        includeEmulator = true;
        includeSystemImages = true;
        systemImageTypes = [ "google_apis" ];
        abiVersions = [ "x86_64" ];
      };

      # Libraries GPUI links to or loads by name while running.
      guiLibs = with pkgs; [ fontconfig freetype libxkbcommon libxcb libx11 wayland vulkan-loader libglvnd ];

      tools = with pkgs; [
        just
        nodejs # runs the afe-spec and afe-verify scripts
        shellcheck
        gitleaks
        dbus # its daemon gives the bus tests a bus of their own
        git
        gh
        pkg-config
      ];
    in
    {
      devShells.${system} = {
        # What CI needs: no Android SDK to download.
        ci = pkgs.mkShell {
          packages = tools ++ [ (rust [ ]) ];
          buildInputs = guiLibs;
        };

        # Builds the Windows program from Linux and runs its tests under Wine: a first
        # check only, a real machine decides (docs/windows-checklist.md).
        windows = pkgs.mkShell {
          packages = tools ++ [
            (rust [ "x86_64-pc-windows-gnu" ])
            pkgs.pkgsCross.mingw-msvcrt-x86_64.stdenv.cc
            pkgs.wineWow64Packages.stable
          ];
          # For the Windows program only: as a buildInput, the Linux build scripts linked it too.
          CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = "-L native=${pkgs.pkgsCross.mingw-msvcrt-x86_64.windows.pthreads}/lib";
          CARGO_BUILD_TARGET = "x86_64-pc-windows-gnu";
          CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "x86_64-w64-mingw32-gcc";
          CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER = "wine";
          WINEDEBUG = "-all";
        };

        # Runs the virtual phone: `just phone`.
        emulator = pkgs.mkShell {
          packages = [ emulated.androidsdk pkgs.jdk17 pkgs.just ];
          ANDROID_HOME = "${emulated.androidsdk}/libexec/android-sdk";
          JAVA_HOME = "${pkgs.jdk17.home}";
        };

        default = pkgs.mkShell {
          packages = tools ++ (with pkgs; [
            (rust [ "aarch64-linux-android" "armv7-linux-androideabi" "x86_64-linux-android" ])
            cargo-about # the notices a release ships
            cargo-tauri
            cargo-ndk
            jdk17
            android.androidsdk # includes adb
          ]);
          buildInputs = guiLibs;
          # GPUI loads these by name while running, and needs a Vulkan driver built for this glibc.
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath guiLibs;
          VK_ADD_DRIVER_FILES = "${pkgs.mesa}/share/vulkan/icd.d";
          ANDROID_HOME = androidHome;
          # Some machines, CI runners among them, set it to a kit of their own.
          ANDROID_SDK_ROOT = androidHome;
          NDK_HOME = "${androidHome}/ndk-bundle";
          ANDROID_NDK_HOME = "${androidHome}/ndk-bundle";
          JAVA_HOME = "${pkgs.jdk17.home}";
        };
      };
    };
}
