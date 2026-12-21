package com.playroadwright.towns

import androidx.core.content.FileProvider
import com.playroadwright.R

// Hands town files to other apps, from the cache folder `FOLDER`. Android
// makes it once as the app starts, before anything is sent. The files of
// an earlier run go then: an app may keep a link and read the file late,
// as a mail app does when the mail goes, so a file stays for the whole
// run that sent it.
class TownFileProvider : FileProvider(R.xml.town_files) {
    override fun onCreate(): Boolean {
        context?.cacheDir?.resolve(FOLDER)?.deleteRecursively()
        return super.onCreate()
    }

    companion object {
        const val FOLDER = "shared"
    }
}
