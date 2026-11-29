import org.junit.Assert.assertEquals
import org.junit.Test

class ManifestClassesTest {
    @Test
    fun componentsAndClassMetaDataAreListed() {
        val xml =
            """
            <manifest xmlns:android="http://schemas.android.com/apk/res/android" package="dev.rosty.contacts">
              <uses-permission android:name="android.permission.INTERNET" />
              <uses-library android:name="androidx.window.extensions" />
              <application android:name="dev.rosty.contacts.RostyContactsApp">
                <activity android:name=".MainActivity"><intent-filter><action android:name="x.y.Z" /></intent-filter></activity>
                <activity-alias android:name=".WaHandoff" android:targetActivity=".MainActivity" />
                <service android:name="androidx.work.impl.foreground.SystemForegroundService" />
                <provider android:name="dev.rosty.contacts.people.PeopleProvider" android:authorities="a">
                  <meta-data android:name="androidx.work.WorkManagerInitializer" android:value="androidx.startup" />
                  <meta-data android:name="com.google.android.geo.api_key" android:value="k" />
                </provider>
              </application>
            </manifest>
            """.trimIndent()
        val refs = ManifestClasses.parse(xml).map { it.className to it.tag }
        assertEquals(
            listOf(
                "dev.rosty.contacts.RostyContactsApp" to "application",
                "dev.rosty.contacts.MainActivity" to "activity",
                "androidx.work.impl.foreground.SystemForegroundService" to "service",
                "dev.rosty.contacts.people.PeopleProvider" to "provider",
                "androidx.work.WorkManagerInitializer" to "meta-data",
            ),
            refs,
        )
    }
}
