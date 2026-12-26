plugins {
    id("com.android.application")
}

android {
    namespace = "com.mazedev.island2"
    compileSdk = 36
    providers.environmentVariable("ANDROID_NDK_VERSION").orNull?.let { ndkVersion = it }

    defaultConfig {
        // Its own id, so it installs next to the Kotlin version.
        applicationId = "com.mazedev.island2"
        minSdk = 30
        targetSdk = 36
        versionCode = (System.getenv("GITHUB_RUN_NUMBER") ?: "1").toInt()
        versionName = "2.0.$versionCode"
    }

    signingConfigs {
        create("shared") {
            // The same key as the Kotlin version. Fine for sideloading; use a private one for a store.
            storeFile = file("debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs["shared"]
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets["main"].jniLibs.srcDir(layout.buildDirectory.dir("rust"))
    lint {
        abortOnError = true
        // Two versions of the app are installed side by side on purpose, and it isn't on Google Play.
        disable += setOf("GradleDependency", "AndroidGradlePluginVersion", "OldTargetApi")
    }
}

// Rust, for each kind of phone. `x86_64` is for emulators.
val rustTargets = mapOf(
    "arm64-v8a" to "aarch64-linux-android",
    "armeabi-v7a" to "armv7-linux-androideabi",
    "x86_64" to "x86_64-linux-android",
)

val rust = tasks.register("rust")
for ((abi, target) in rustTargets) {
    val build = tasks.register<Exec>("rust-$abi") {
        val root = rootDir.parentFile
        workingDir = root
        val host = if (System.getProperty("os.name").startsWith("Windows")) "windows-x86_64"
            else if (System.getProperty("os.name").startsWith("Mac")) "darwin-x86_64" else "linux-x86_64"
        val clang = target.replace("armv7-", "armv7a-") + android.defaultConfig.minSdk + "-clang" +
            if (host.startsWith("windows")) ".cmd" else ""
        val linker = android.ndkDirectory.resolve("toolchains/llvm/prebuilt/$host/bin/$clang")
        environment("CARGO_TARGET_${target.uppercase().replace('-', '_')}_LINKER", linker.path)
        // Phones with 16 KB memory pages need the library aligned to match.
        environment("CARGO_TARGET_${target.uppercase().replace('-', '_')}_RUSTFLAGS", "-Clink-arg=-Wl,-z,max-page-size=16384")
        commandLine("cargo", "build", "--release", "-p", "maze-jni", "--target", target)
        inputs.files(fileTree(root) { include("crates/**", "Cargo.*") })
        val out = layout.buildDirectory.file("rust/$abi/libmaze.so")
        outputs.file(out)
        doLast { root.resolve("target/$target/release/libmaze.so").copyTo(out.get().asFile, overwrite = true) }
    }
    rust.configure { dependsOn(build) }
}
tasks.named("preBuild") { dependsOn(rust) }
