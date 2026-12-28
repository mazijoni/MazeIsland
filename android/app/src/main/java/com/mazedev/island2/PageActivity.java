package com.mazedev.island2;

import android.app.Activity;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.EditText;

/** One note, full screen. Saves while typing. */
public final class PageActivity extends Activity {
    static final String ID = "id";
    private Notes notes;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Ui.load(this);
        notes = Notes.get(this);
        Notes.Page page = notes.find(getIntent().getLongExtra(ID, 0));
        if (page == null) {
            finish();
            return;
        }
        EditText e = new EditText(this);
        e.setBackgroundColor(Ui.BACK);
        e.setTextColor(Ui.INK);
        e.setHintTextColor(Ui.DIM);
        e.setHint(R.string.write_here);
        e.setTextSize(17);
        e.setLineSpacing(0, 1.2f);
        e.setGravity(Gravity.TOP | Gravity.START);
        e.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
        e.setText(page.text);
        e.setSelection(page.text.length());
        e.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                notes.write(page, s.toString());
            }
        });
        int side = Ui.dp(this, 20);
        e.setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets b = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            v.setPadding(b.left + side, b.top + side, b.right + side, b.bottom + side);
            return insets;
        });
        setContentView(e);
        if (page.blank()) {
            e.requestFocus();
            getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        notes.changed();
        notes.flush();
    }
}
