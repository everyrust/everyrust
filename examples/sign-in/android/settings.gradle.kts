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

rootProject.name = "SignInExample"

include(
    ":app",
    ":everyrust-ui",
    ":everyrust-sign-in",
    ":everyrust-web-view",
)

project(":everyrust-ui").projectDir = file("../../../android/everyrust-ui")

project(":everyrust-sign-in").projectDir = file("../../../android/everyrust-sign-in")

project(":everyrust-web-view").projectDir = file("../../../android/everyrust-web-view")
