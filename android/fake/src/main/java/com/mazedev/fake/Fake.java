package com.mazedev.fake;

import android.app.RemoteInput;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;

/** Writes to the log what was pressed, so the test can check it. */
public final class Fake extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        Bundle reply = RemoteInput.getResultsFromIntent(i);
        Log.i("FakeApps", i.getStringExtra("say") + (reply == null ? "" : ": " + reply.getCharSequence("text")));
    }
}
