pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "MazeIsland"
include(":app")
// Pretends to be a music player, clock, phone and chat app, for the emulator test.
include(":fake")
