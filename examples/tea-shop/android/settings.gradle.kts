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
    ":everyrust-notifications",
    ":everyrust-files",
    ":everyrust-unlock",
    ":everyrust-maps",
    ":everyrust-scan",
    ":everyrust-sound",
)

project(":everyrust-ui").projectDir = file("../../../android/everyrust-ui")

project(":everyrust-share").projectDir = file("../../../android/everyrust-share")

project(":everyrust-photos").projectDir = file("../../../android/everyrust-photos")

project(":everyrust-notifications").projectDir = file("../../../android/everyrust-notifications")
project(":everyrust-device").projectDir = file("../../../android/everyrust-device")

project(":everyrust-files").projectDir = file("../../../android/everyrust-files")

project(":everyrust-unlock").projectDir = file("../../../android/everyrust-unlock")

project(":everyrust-maps").projectDir = file("../../../android/everyrust-maps")

project(":everyrust-scan").projectDir = file("../../../android/everyrust-scan")

project(":everyrust-sound").projectDir = file("../../../android/everyrust-sound")
