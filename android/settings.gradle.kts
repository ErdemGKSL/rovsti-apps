pluginManagement {
    includeBuild("build-logic")
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "rosty-android"

include(":core-bridge")
include(":design")
include(":catalog")
include(":testing")
include(":platform")
include(":wa")
include(":map")
include(":shell")
include(":people")
include(":contacts")
include(":phone")
include(":messages")
include(":stops")
include(":benchmark")
