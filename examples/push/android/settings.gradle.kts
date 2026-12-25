pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "PushExample"

include(
    ":app",
    ":everyrust-ui",
    ":everyrust-share",
    ":everyrust-push",
    ":everyrust-notifications",
)

project(":everyrust-ui").projectDir = file("../../../android/everyrust-ui")

project(":everyrust-share").projectDir = file("../../../android/everyrust-share")

project(":everyrust-notifications").projectDir = file("../../../android/everyrust-notifications")

project(":everyrust-push").projectDir = file("../../../android/everyrust-push")
