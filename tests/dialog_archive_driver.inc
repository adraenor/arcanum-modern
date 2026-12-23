/* Included only by the synthetic DLG integration fixture. */
static TigTextEncoding declared_encoding(const char *root) {
  char path[260];
  snprintf(path, sizeof(path), "%s/pack.json", root);
  FILE *f = fopen(path, "rb");
  if (f == NULL)
    return TIG_TEXT_UNKNOWN;
  uint8_t bytes[128];
  size_t n = fread(bytes, 1, sizeof(bytes), f);
  TigTextEncoding encoding = feof(f) && !ferror(f) ? dialog_pack_declared_encoding(bytes,n) : TIG_TEXT_UNKNOWN;
  assert(!fclose(f));
  return encoding;
}

static uint64_t check_line(const char *path, TigFileSourceKind kind,
                           bool marked, bool full) {
  TigFile *opened = tig_file_fopen(path, "rt");
  assert(opened != NULL);
  TigFileSource source = tig_file_source(opened);
  assert(source.kind == kind);
  assert(!tig_file_fclose(opened));

  memset(&file, 0, sizeof(file));
  SDL_strlcpy(file.path, path, sizeof(file.path));
  dialog_load_internal(&file);
  assert(file.entries_length == 1);
  if (file.confirmed_utf8 != full) {
    fprintf(
        stderr,
        "%s: source kind %d, utf8 mark %d; stock %zu bytes, full buffer %s\n",
        path, (int)source.kind, (int)(source.encoding == TIG_TEXT_UTF8),
        strlen(file.entries[0].str),
        file.entries[0].full_text == NULL ? "absent" : "present");
  }
  assert(file.confirmed_utf8 == full && (source.encoding == TIG_TEXT_UTF8) == marked);
  DialogFileEntry *e = &file.entries[0];
  DialogState *live = &stru_66DAB8[0].state;
  dialog_ui_clear_text();
  if (full) {
    assert(dialog_publish_prose(live, 0, e->full_text, e->str, ""));
    const char *modern = dialog_ui_full_text(live, 0);
    assert(modern != NULL && strlen(modern) == 1204 &&
           !strcmp(modern + 1200, "TAIL"));
    assert(strlen(live->reply) == 998 && !memcmp(live->reply, modern, 998));
    for (size_t i = 0; i < 1200; i += 2)
      assert((uint8_t)modern[i] == 0xd0 && (uint8_t)modern[i + 1] == 0x96);
  } else {
    assert(e->full_text == NULL &&
           !dialog_publish_prose(live, 0, e->full_text, e->str, ""));
    sub_416B00(REPLY_W(live), e->str, live);
    assert(!dialog_ui_full_text(live, 0));
    if (kind == TIG_FILE_SOURCE_DATABASE)
      assert(!strcmp(live->reply, "stock"));
    else
      assert(strlen(live->reply) == 999 && (uint8_t)live->reply[998] == 0xd0);
  }
  dialog_entry_free(e);
  free(file.entries);
  return source.repository_id;
}

static void check_mes_view(const char* path, MesTextView view, const char* expected, bool decoded)
{
    MesFile mes = {0};
    current_mes_file_path = path;
    mes_load_internal(&mes,NULL,path,view);
    if (mes.decoded_display != decoded || mes.num_entries != 2) fprintf(stderr,"view=%d decoded=%d expected=%d entries=%d path=%s\n",view,mes.decoded_display,decoded,mes.num_entries,path);
    assert(mes.decoded_display == decoded && mes.num_entries == 2);
    assert(mes.entries[0].num == 1 && !strcmp(mes.entries[0].str,expected));
    assert(mes.entries[1].num == 2 && !strcmp(mes.entries[1].str,"mes/path.dat"));
    free(mes.entries);
    free(mes.data);
}

static void check_declared_legacy_fallback(void)
{
    assert(tig_file_repository_add_encoded_archive("legacy.dat",TIG_TEXT_WINDOWS_1251));
    assert(tig_file_repository_add_pack("pack", declared_encoding));

    const char* dlg = "dlg/fallback.dlg";
    TigFile* opened = tig_file_fopen(dlg,"rt");
    assert(opened != NULL && tig_file_source(opened).kind == TIG_FILE_SOURCE_DATABASE
           && tig_file_source(opened).encoding == TIG_TEXT_WINDOWS_1251);
    assert(!tig_file_fclose(opened));
    memset(&file,0,sizeof(file));SDL_strlcpy(file.path,dlg,sizeof(file.path));
    dialog_load_internal(&file);
    assert(file.source_encoding == TIG_TEXT_WINDOWS_1251 && !file.confirmed_utf8 && file.entries_length == 1);
    DialogFileEntry* e=&file.entries[0];
    assert(e->full_text == NULL && !strcmp(e->str,"\xC2\xB3\xEA\xF2\xEE\xF0 @broken"));
    assert(e->num == 100 && e->response_val == 101 && !strcmp(e->actions,"command") && !strcmp(e->conditions,"17"));
    DialogState* live=&stru_66DAB8[0].state;
    dialog_ui_clear_text();
    assert(dialog_publish_prose(live,0,e->full_text,e->str,""));
    /* C2 B3 is valid UTF-8 by coincidence; the declaration wins. */
    assert(!strcmp(live->reply,"Віктор @broken") && !strcmp(dialog_ui_full_text(live,0),"Віктор @broken"));
    assert(dialog_publish_prose(live,0,e->full_female,e->data.female_str,""));
    assert(!strcmp(live->reply,"Пётр"));
    assert(!strcmp(e->str,"\xC2\xB3\xEA\xF2\xEE\xF0 @broken"));
    global_utf8=false;
    assert(!dialog_publish_prose(live,0,e->full_text,e->str,""));
    global_utf8=true;
    dialog_entry_free(e);free(file.entries);

    const char* mes="mes\\gamebook.mes";
    check_mes_view(mes,MES_TEXT_DEFAULT,"\xC2\xB3\xEA\xF2\xEE\xF0",false);
    check_mes_view(mes,MES_TEXT_DISPLAY,"Віктор",true);
    opened=tig_file_fopen_repository("legacy.dat",mes);
    assert(opened && tig_file_source(opened).encoding==TIG_TEXT_WINDOWS_1251 && !tig_file_fclose(opened));

    /* A higher loose, verified UTF-8 pack winner retains its original bytes. */
    FILE* out=fopen("pack/mes/gamebook.mes","wb");
    assert(out && fputs("{1}{Žluťoučký}{2}{mes/path.dat}\n",out)>=0 && !fclose(out));
    /* Repository lookup caches a prior absence; remount just as the real
     * module transition does rather than changing resource search behavior. */
    assert(tig_file_repository_remove_all());
    assert(tig_file_repository_add_encoded_archive("legacy.dat",TIG_TEXT_WINDOWS_1251));
    assert(tig_file_repository_add_pack("pack", declared_encoding));
    check_mes_view(mes,MES_TEXT_DISPLAY,"Žluťoučký",false);
    opened=tig_file_fopen(mes,"r+b");
    assert(opened && tig_file_source(opened).encoding==TIG_TEXT_UNKNOWN && !tig_file_fclose(opened));
    assert(tig_file_repository_add("shadow"));
    check_mes_view(mes,MES_TEXT_DISPLAY,"shadow \xE9",false);
    opened=tig_file_fopen("./pack/mes/gamebook.mes","rt");
    assert(opened && tig_file_source(opened).encoding==TIG_TEXT_UNKNOWN && !tig_file_fclose(opened));
    assert(tig_file_repository_remove_all());
    /* A different source code page under the same game UTF-8 setting. */
    assert(tig_file_repository_add("legacy1252.dat"));
    opened=tig_file_fopen("dlg/fallback.dlg","rt");
    assert(opened && tig_file_source(opened).encoding==TIG_TEXT_UNKNOWN);
    uint64_t original_id=tig_file_source(opened).repository_id;
    tig_file_repository_set_archive_encoding("legacy1252.dat",TIG_TEXT_WINDOWS_1252);
    assert(tig_file_source(opened).encoding==TIG_TEXT_UNKNOWN && !tig_file_fclose(opened));
    opened=tig_file_fopen("dlg/fallback.dlg","rt");
    assert(opened && tig_file_source(opened).encoding==TIG_TEXT_WINDOWS_1252
        && tig_file_source(opened).repository_id==original_id && !tig_file_fclose(opened));
    memset(&file,0,sizeof(file));SDL_strlcpy(file.path,dlg,sizeof(file.path));
    dialog_load_internal(&file);
    assert(file.source_encoding == TIG_TEXT_WINDOWS_1252 && !file.confirmed_utf8 && file.entries_length == 1);
    e=&file.entries[0];
    assert(dialog_publish_prose(live,0,e->full_text,e->str,""));
    assert(!strcmp(live->reply,"Français… @broken") && !strcmp(dialog_ui_full_text(live,0),"Français… @broken"));
    assert(dialog_publish_prose(live,0,e->full_female,e->data.female_str,""));
    assert(!strcmp(live->reply,"José"));
    dialog_entry_free(e);free(file.entries);
    check_mes_view(mes,MES_TEXT_DISPLAY,"Français…",true);
    check_mes_view(mes,MES_TEXT_DEFAULT,"Fran\xE7" "ais\x85",false);
    assert(tig_file_repository_remove_all());
    puts("PASS: actual missing-pack DAT CP1251 and CP1252 DLG/MES fallback; raw controls retained, UTF8/unknown/writable precedence");
}

static void check_stock_metadata(void)
{
    const char* stock=".\\Modules\\Vormantown.dat";
    const char* mes="mes/gamebook.mes";
    const char* dlg="dlg/fallback.dlg";
    const char* raw="Jos\xE9\x92s\x85 \xC3\xA9";
    assert(tig_file_repository_add(stock));
    /* Unready stock preserves prior raw behavior; declaring the same mounted
     * stock archive later changes only its open-time provenance. */
    check_mes_view(mes,MES_TEXT_DISPLAY,raw,false);
    assert(tig_file_repository_add("arcanum9.dat"));
    TigFile* opened=tig_file_fopen(mes,"rt");
    assert(opened && tig_file_source(opened).encoding==TIG_TEXT_UNKNOWN);
    uint64_t stray_id=tig_file_source(opened).repository_id;
    assert(!tig_file_fclose(opened));
    tig_file_repository_set_archive_encoding(stock,TIG_TEXT_WINDOWS_1252);
    opened=tig_file_fopen(mes,"rt");
    assert(opened && tig_file_source(opened).repository_id==stray_id
        && tig_file_source(opened).encoding==TIG_TEXT_UNKNOWN && !tig_file_fclose(opened));
    /* Simulate the stock module being remounted above stray global data. */
    assert(tig_file_repository_add(stock));
    check_mes_view(mes,MES_TEXT_DISPLAY,raw,false);
    tig_file_repository_set_archive_encoding(stock,TIG_TEXT_WINDOWS_1252);
    check_mes_view(mes,MES_TEXT_DEFAULT,raw,false);
    check_mes_view(mes,MES_TEXT_DISPLAY,"José’s… Ã©",true);
    memset(&file,0,sizeof(file));SDL_strlcpy(file.path,dlg,sizeof(file.path));
    dialog_load_internal(&file);
    assert(file.source_encoding==TIG_TEXT_WINDOWS_1252);
    DialogFileEntry* e=&file.entries[0];
    DialogState* live=&stru_66DAB8[0].state;
    dialog_ui_clear_text();
    assert(dialog_publish_prose(live,0,e->full_text,e->str,""));
    assert(!strcmp(live->reply,"José’s… Ã© @broken")
        && !strcmp(dialog_ui_full_text(live,0),"José’s… Ã© @broken"));
    dialog_entry_free(e);free(file.entries);
    tig_file_repository_set_archive_encoding(stock,TIG_TEXT_UNKNOWN);
    check_mes_view(mes,MES_TEXT_DISPLAY,raw,false);
    assert(tig_file_repository_remove_all());
    puts("PASS: synthetic stock Vormantown mount metadata, CP1252 C3 A9, Modern/Classic prose, raw bytes and precedence unchanged");
}

int main(void) {
  use_codec();
  check_stock_metadata();
  const char *path = "dlg/override.dlg";
  assert(tig_file_repository_add("stock.dat"));
  assert(tig_file_repository_add_pack("pack", declared_encoding));
  uint64_t pack =
      check_line("dlg/new.dlg", TIG_FILE_SOURCE_DIRECTORY, true, true);
  assert(pack &&
         check_line(path, TIG_FILE_SOURCE_CHANGED_ENTRY, true, true) == pack);
  /* Case-fold resolution selects an unverified spelling after mount. */
  assert(rename("pack", "PACK") == 0);
  assert(check_line(path, TIG_FILE_SOURCE_CHANGED_ENTRY, false, false) == pack);
  assert(rename("PACK", "pack") == 0);

  /* A different marked path must not confer its mark on a higher loose winner.
   */
  assert(tig_file_repository_add_pack("shadow", declared_encoding));
  uint64_t shadow =
      check_line(path, TIG_FILE_SOURCE_CHANGED_ENTRY, false, false);
  assert(shadow && shadow != pack);
  assert(tig_file_repository_add_pack("pack", declared_encoding));

  TigFile *writable = tig_file_fopen(path, "r+b");
  assert(writable && tig_file_source(writable).encoding == TIG_TEXT_UNKNOWN);
  assert(
      !tig_file_check_raw_utf8_pack(writable, dialog_utf8_validate_plain_file));
  assert(!tig_file_fclose(writable));

  /* Replace the path after open: raw validation must use the original FILE. */
  assert(rename("pack/dlg/override.dlg", "pack/dlg/good") == 0);
  FILE *f = fopen("pack/dlg/override.dlg", "wb");
  assert(f != NULL && fputc(0xff, f) != EOF && !fclose(f));
  TigFile *opened = tig_file_fopen(path, "rt");
  assert(opened != NULL && tig_file_source(opened).encoding == TIG_TEXT_UTF8);
  assert(rename("pack/dlg/good", "pack/dlg/override.dlg") == 0);
  assert(
      !tig_file_check_raw_utf8_pack(opened, dialog_utf8_validate_plain_file));
  assert(!tig_file_fclose(opened));
  f = fopen("pack/dlg/override.dlg", "ab");
  assert(f != NULL && fputc(0xff, f) != EOF && !fclose(f));
  check_line(path, TIG_FILE_SOURCE_CHANGED_ENTRY, true, false);
  check_line("./pack/dlg/override.dlg", TIG_FILE_SOURCE_DIRECT, false, false);
  assert(tig_file_repository_remove_all());

  assert(tig_file_repository_add("stock.dat"));
  check_line(path, TIG_FILE_SOURCE_DATABASE, false, false);
  assert(tig_file_repository_remove_all());
  puts("PASS: real DAT lookup + loose pack -> Classic 998 / Modern 1204 "
       "including TAIL; legacy and raw-stream controls");
  check_declared_legacy_fallback();
}
