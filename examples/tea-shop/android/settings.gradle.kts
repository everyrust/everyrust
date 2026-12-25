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

rootProject.name = "TeaShop"

include(
    ":app",
    ":everyrust-ui",
    ":everyrust-share",
    ":everyrust-photos",
    ":everyrust-device",
    ":everyrust-files",
)

project(":everyrust-ui").projectDir = file("../../../android/everyrust-ui")

project(":everyrust-share").projectDir = file("../../../android/everyrust-share")

project(":everyrust-photos").projectDir = file("../../../android/everyrust-photos")

project(":everyrust-device").projectDir = file("../../../android/everyrust-device")

project(":everyrust-files").projectDir = file("../../../android/everyrust-files")
