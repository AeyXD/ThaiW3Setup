"""HUD position patch and option checks (needs the game scripts)."""
import os, re, sys
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from gamepath import GAME
from dataclasses import replace
from pathlib import Path

from core.options import InstallOptions
from core.script_patcher import ScriptOptions, build_scripts
from gui.hud_layout_dialog import clamp_offset

MODULES = Path(GAME) / "content/content0/scripts/game/gui/hud/modules"


def scripts(**kw) -> dict[str, str]:
    return {k: v.decode("latin-1") for k, v in build_scripts(MODULES, ScriptOptions(**kw)).items()}


def test_default_patch():
    out = scripts()
    sub, dlg = out["hudModuleSubtitles.ws"], out["hudModuleDialog.ws"]
    assert "default m_off_x = 0.0;" in sub and "default m_width_pct = 100.0;" in sub
    assert "* m_width_pct / 100.0" in sub
    assert "FlashArgNumber( theGame.GetUIHorizontalFrameScale() ) )" not in sub
    assert "return super.UpdateScale" not in sub
    assert sub.count("ModThaiPlace( flashModule );") == 2
    assert dlg.count("protected function UpdateScale(") == 1
    assert dlg.count("private function ModThaiPlace(") == 1
    assert '"mcSubtitlesContainer"' in dlg and '"mcOptionContainer"' in dlg
    assert "default m_line_x = 0.0;" in dlg and "default m_choice_y = 0.0;" in dlg
    assert "default m_choice_pct = 100.0;" in dlg
    assert "choices.SetXScale( m_choice_bsx * m_choice_pct / 100.0 );" in dlg
    # dialogue lines/choices re-place after Flash resets (not only in UpdateScale)
    dlg_n = dlg.replace("\r\n", "\n")
    assert "m_line_base_set" in dlg_n and "m_choice_base_set" in dlg_n
    assert "if ( !line || !choices )" not in dlg_n
    assert dlg_n.count("ModThaiPlace( GetModuleFlash() );") >= 3
    assert "ModThaiPlace( GetModuleFlash() );\n\t\ttext = StrReplaceAll(text, \"<br><br>[\"" in dlg_n


def test_moved_patch():
    out = scripts(sub_x=-5, sub_y=-12.5, sub_width=120, dialog_x=3, dialog_y=-8, choice_x=-20, choice_y=10,
                  choice_scale=130)
    sub, dlg = out["hudModuleSubtitles.ws"], out["hudModuleDialog.ws"]
    assert "default m_choice_pct = 130.0;" in dlg
    assert "default m_off_x = -5.0;" in sub and "default m_off_y = -12.5;" in sub
    assert "default m_width_pct = 120.0;" in sub
    assert "default m_line_x = 3.0;" in dlg and "default m_line_y = -8.0;" in dlg
    assert "default m_choice_x = -20.0;" in dlg and "default m_choice_y = 10.0;" in dlg
    # each class keeps balanced braces
    for text in (sub, dlg):
        assert text.count("{") == text.count("}")


def test_multiline_double():
    # combine() writes "<br><br>[" after multi-line Thai; every "  [" split turns it back first
    out = scripts()
    expected = {"hudModuleSubtitles.ws": ["htmlString"], "hudModuleDialog.ws": ["text", "text", "lastSetChoices[ i ].description"],
                "hudModuleOneliners.ws": ["value"], "hudModuleQuests.ws": ["questName"]}
    for name, variables in expected.items():
        text = out[name]
        for var in set(variables):
            line = f'{var} = StrReplaceAll({var}, "<br><br>[", "  [");'
            assert text.count(line) == variables.count(var), (name, var)
            assert text.index(line) < text.index(f'StrContains({var}, "  [")' if var != "text" and var != "htmlString"
                                                 else f'StrReplaceAll({var}, "  [",'), (name, var)


def test_dialog_speaker():
    dlg = scripts()["hudModuleDialog.ws"].replace("\r\n", "\n")
    assert dlg.count("private function ModThaiFindSpeaker() : CActor") == 1
    assert dlg.count("m_spk_raw = text;") == 1
    assert dlg.count("ModThaiSentenceSet( text, alternativeUI );") == 1
    assert dlg.count("m_fxSentenceSetSFF.InvokeSelfOneArg( FlashArgString( text ) );") == 1  # inside ModThaiSentenceSet
    assert "prefix + m_spk_text" in dlg and "m_spk_wait = 0.5;" in dlg
    assert dlg.index("m_spk_wait = 0.0;\n\t\t// mod thai\n\t\tif(!ep1hack)") > 0
    assert "private var m_spk_actor		: CActor;" in dlg
    assert "m_spk_unsure = true;" in dlg
    assert "prefix == \"\" || m_spk_unsure" in dlg
    # interrupter wins: do not return the player solely because they are still speaking
    assert "if ( thePlayer.IsSpeaking() )\n\t\t{\n\t\t\treturn thePlayer;\n\t\t}" not in dlg
    assert '"#5ACCF7"' in dlg
    assert dlg.count("{") == dlg.count("}")

    plain = scripts(speaker_colors=False)["hudModuleDialog.ws"]
    assert "color = m_color1;" in plain and '"#5ACCF7"' not in plain


def test_choice_speaker():
    for colors in (True, False):
        dlg = scripts(speaker_colors=colors)["hudModuleDialog.ws"].replace("\r\n", "\n")
        assert dlg.count("private function ModThaiPreviousSet( line : string )") == 1
        assert dlg.count("ModThaiPreviousSet( text );") == 1
        assert dlg.count("m_fxPreviousSentenceSetSFF.InvokeSelfOneArg( FlashArgString( text ) );") == 0
        assert dlg.count("m_prev_same = ( text == m_spk_raw );") == 1
        assert dlg.count("m_spk_last = prefix;") == 3  # SentenceSet + empty-name tick + interrupter tick
        assert "else if ( !m_spk_actor || !m_spk_actor.IsSpeaking() )" in dlg
        assert dlg.index("m_choices_alt = alternativeUI;") < dlg.index("SendDialogChoicesToUI(choices, true);")
        # the player's name borrows tfSubtitles above the choice list, apart from the choices themselves
        assert re.search(r'SetMemberFlashString\( "prefix",\s*prefix \);', dlg)
        header = dlg.index("ModThaiHeaderSet( choices.Size() > 0 );")
        assert dlg.index("private function SendDialogChoicesToUI(") < header < dlg.index('"hud.dialog.choices"')
        assert dlg.count("system.SendSignal( SSST_Accept, index );\n\t\t\t// mod thai\n\t\t\tModThaiHeaderOff();") >= 1
        assert dlg.count("ModThaiHeaderOff();") == 5  # choices hidden, new line, two accept paths, choice timeout hidden
        assert "if ( !m_hdr_on || m_sent_on )" in dlg
        assert "m_sent_on = ( m_spk_raw != \"\" && !theGame.isDialogDisplayDisabled );" in dlg
        assert "if ( !ep1hack )\n\t\t{\n\t\t\tm_sent_on = false;\n\t\t}" in dlg
        assert "if ( m_spk_wait > 0.0 && !m_hdr_on )" in dlg
        assert "m_fxChoiceTimeoutHideSFF.InvokeSelf();\n\t\t// mod thai\n\t\tModThaiHeaderOff();" in dlg
        sentence = dlg.index("private function ModThaiSentenceSet(")
        assert dlg.index("ModThaiHeaderOff();", sentence) < dlg.index("m_fxSentenceSetSFF.InvokeSelfOneArg", sentence)
        tick = dlg.index("event OnTick( timeDelta : float )")
        assert dlg.index("ModThaiHeaderTick();", tick) < dlg.index("function UpdateCanBeSkipped", tick)
        assert dlg.count("{") == dlg.count("}")


def test_sub_speaker_colors():
    # names from the Thai name tabs no longer read "Geralt", so the translated name counts too
    sub = scripts()["hudModuleSubtitles.ws"]
    assert 'speakerNameDisplayText == GetLocStringByKeyExt("geralt")' in sub
    assert 'speakerNameDisplayText == GetLocStringByKeyExt("ciri")' in sub


def test_hide_speaker():
    for dialog in (True, False):
        for sub in (True, False):
            out = scripts(show_speaker_dialog=dialog, show_speaker_sub=sub)
            dlg = out["hudModuleDialog.ws"].replace("\r\n", "\n")
            subs = out["hudModuleSubtitles.ws"].replace("\r\n", "\n")
            assert ("private function ModThaiFindSpeaker() : CActor" in dlg) == dialog
            assert ("ModThaiSentenceSet( text, alternativeUI );" in dlg) == dialog
            assert ('GetLocStringByKeyExt("Witold")' in dlg) == dialog
            assert ("ModThaiPreviousSet( text );" in dlg) == dialog
            if not dialog:
                assert dlg.count("m_fxSentenceSetSFF.InvokeSelfOneArg( FlashArgString( text ) );") == 1
                assert "m_fxPreviousSentenceSetSFF.InvokeSelfOneArg( FlashArgString( text ) );" in dlg
                tick = dlg.index("event OnTick( timeDelta : float )")
                assert "ModThaiPlace( GetModuleFlash() );" in dlg[tick:dlg.index("public function UpdateCanBeSkipped")]
                sent = dlg.index("m_fxSentenceSetSFF.InvokeSelfOneArg( FlashArgString( text ) );")
                assert "ModThaiPlace( GetModuleFlash() );" in dlg[sent:sent + 160]
                prev = dlg.index("m_fxPreviousSentenceSetSFF.InvokeSelfOneArg( FlashArgString( text ) );")
                assert "ModThaiPlace( GetModuleFlash() );" in dlg[prev:prev + 160]
            # position still re-applied when speaker names are hidden (cutscene / dialogue lines)
            assert "ModThaiPlace( GetModuleFlash() );\n\t\ttext = StrReplaceAll(text, \"<br><br>[\"" in dlg
            place_at = dlg.index("ModThaiPlace( GetModuleFlash() );")
            choices_at = dlg.index('"hud.dialog.choices"')
            assert place_at < choices_at
            hide = '\t\t\tspeakerNameDisplayText = "";\n\t\t\t// mod thai\n\t\t\tif(speakerNameDisplayText != ""'
            assert (hide in subs) == (not sub)
            assert ('speakerNameDisplayText == GetLocStringByKeyExt("geralt")' in subs) == sub
            if not sub:
                assert subs.index('speakerNameDisplayText = "";\n\t\t// mod thai\n\t\tm_fxAddSubtitleSFF') > 0
            assert dlg.count("{") == dlg.count("}") and subs.count("{") == subs.count("}")


def test_validate():
    InstallOptions(sub_x=100, sub_y=-100, sub_width=150, dialog_x=12.5, choice_x=-75, choice_scale=250).validate()
    for bad in (dict(sub_x=100.5), dict(dialog_y=-110), dict(choice_x=101), dict(layout_bg="nope"), dict(sub_width=40), dict(sub_width=12.5), dict(sub_x="1"),
                dict(choice_scale=45), dict(choice_scale=255), dict(choice_scale=100.5),
                dict(speaker_color_geralt="blue"), dict(speaker_color_ciri="#123"), dict(speaker_color_other="#GGGGGG")):
        try:
            replace(InstallOptions(), **bad).validate()
        except ValueError:
            continue
        raise AssertionError(f"accepted {bad}")


def test_custom_speaker_colors():
    out = scripts(speaker_color_geralt="#112233", speaker_color_ciri="#445566", speaker_color_other="#778899")
    dlg = out["hudModuleDialog.ws"]
    sub = out["hudModuleSubtitles.ws"]
    assert 'color = "#112233";' in dlg
    assert 'color = "#445566";' in dlg
    assert 'color = "#778899";' in dlg
    assert "<FONT COLOR='#112233'>" in sub
    assert "<FONT COLOR='#445566'>" in sub
    assert "<FONT COLOR='#778899'>" in sub


def test_clamp():
    assert clamp_offset(100, 50, 400, 0) == 0
    assert clamp_offset(0, 10, 10000, 150) == 100       # capped by OFFSET_LIMIT
    assert clamp_offset(300, 50, 400, 50) == 12.5       # right edge at 350 -> 400
    assert clamp_offset(100, 50, 400, -40) == -25       # left edge at 0
    assert clamp_offset(100, 50, 400, 3.3) == 3.5       # 0.5 steps


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)
