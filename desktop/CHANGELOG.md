# Changelog

## [0.5.0](https://github.com/opensome/some/compare/desktop-v0.4.0...desktop-v0.5.0) (2026-12-26)


### Features

* choose the quality of downloaded videos ([f043115](https://github.com/opensome/some/commit/f043115243a23ba466a447323473a87b9321d785))
* **core:** find the newest release of each app ([764f3e0](https://github.com/opensome/some/commit/764f3e0830d4a144e95c29fb29611be7f0c79c99))
* **core:** keep the library the same on paired devices ([6ee49d2](https://github.com/opensome/some/commit/6ee49d2383bed578809f30653301695719cc6ca3))
* **core:** keep the user's library in one SQLite database ([08782ff](https://github.com/opensome/some/commit/08782ffcb5d2e1b575ca95d52b647fa0fb30ec86))
* **core:** save videos in any quality up to 4K ([9a04c71](https://github.com/opensome/some/commit/9a04c71b7d3c2f8b2114e243f08f4366d6d41e69))
* **desktop:** choose the quality of downloaded videos ([59b8b1e](https://github.com/opensome/some/commit/59b8b1e017d76c24f8d7dd403db64f3ce3aeac42))
* **desktop:** sync the library with paired devices ([a09690e](https://github.com/opensome/some/commit/a09690e256d497a970acc0144bc8ff210d3b08c4))
* **desktop:** tell of new versions and add About to settings ([0ba2190](https://github.com/opensome/some/commit/0ba219098738ebe58f8436223519d66698aca9ca))
* **desktop:** write what goes wrong to a log file ([da9fcc6](https://github.com/opensome/some/commit/da9fcc681470fec75a5c149daa28568b31bb2345))
* **mobile:** choose the quality of downloaded videos ([2fff55d](https://github.com/opensome/some/commit/2fff55d342abadc0ac3b6a28aa652464ee455bb1))
* sync the library between devices and tell of new versions ([9f65146](https://github.com/opensome/some/commit/9f651466ae508eef127116565e1fa00431377d22))


### Bug Fixes

* **core:** tell YouTube's bot check apart from videos that can't be played ([ae8b699](https://github.com/opensome/some/commit/ae8b699b18a650f9f26ca32a0a2189d4042cc184))
* **desktop:** wait instead of skipping songs when YouTube takes the app for a bot ([e800e92](https://github.com/opensome/some/commit/e800e9215ac35a0c918e435dc0d58fcceee9e235))


### Refactoring

* **desktop:** keep the library in the shared database ([a5e9a52](https://github.com/opensome/some/commit/a5e9a522492969193c0b140ebc8c22902e1b4fc1))
* **mobile:** keep the library in the shared database ([a33f6da](https://github.com/opensome/some/commit/a33f6da0e68439bee2b7a50ea1c2a873c5249ba0))

## [0.4.0](https://github.com/opensome/some/compare/desktop-v0.3.0...desktop-v0.4.0) (2026-12-26)


### Features

* add media editing tools and improve nearby transfers ([18c3196](https://github.com/opensome/some/commit/18c31968d31f6163a3362de2170ca34d6cfb6122))
* **core:** correct what songs say about themselves ([3ff1928](https://github.com/opensome/some/commit/3ff192888796695b2ec0e13c02aba119da9e95c8))
* **core:** cut FLAC and WAV files ([5723b7d](https://github.com/opensome/some/commit/5723b7d572d07daac78ee1857978b14e12bce37b))
* **core:** cut MKV, WebM, and Opus files ([cab17cd](https://github.com/opensome/some/commit/cab17cde2deb6e166eaa3ca86349e160bd147c14))
* **core:** cut MP3 files to the sample ([c5458dd](https://github.com/opensome/some/commit/c5458ddf86a13cac686560c9b8feb4758c813c77))
* **core:** cut videos and take their sound without coding them anew ([3b5c6d5](https://github.com/opensome/some/commit/3b5c6d5512c6486bd960d23897c7960a37bcd268))
* **core:** follow every file of a transfer by itself ([cf3e844](https://github.com/opensome/some/commit/cf3e844890d662acf3d576b6e9a8205c88bad43c))
* **core:** tell the place of an arriving file in its transfer ([cac7611](https://github.com/opensome/some/commit/cac76115b7ea0fb9d7f208218676b96c320eba9b))
* **desktop:** ask about an offer in few words and say when it's taken back ([d728194](https://github.com/opensome/some/commit/d728194da1c78eebd1254d19dd4614faccbc0b0f))
* **desktop:** correct what a song says about itself, and its cover ([719d063](https://github.com/opensome/some/commit/719d063910276f2033c51237a907717a15ed232d))
* **desktop:** cut a part out of a song or a video ([1af3210](https://github.com/opensome/some/commit/1af3210a56a011961004b90fa03bc1d0643e1e04))
* **desktop:** lay out the buttons of a transfer like the phone in a narrow window ([57b5167](https://github.com/opensome/some/commit/57b516717df59b1eb91a457e2563d4da32c890cb))
* **desktop:** let every list say of a song what its file does ([2937b8e](https://github.com/opensome/some/commit/2937b8e8739f1a2dacc9f2195c0f927ee62ad444))
* **desktop:** let every page fill the window's width ([513270d](https://github.com/opensome/some/commit/513270dec131ec4f41e65bd06b4c48b03a16db9e))
* **desktop:** let the player tell the shape of its picture ([9421142](https://github.com/opensome/some/commit/9421142d7f95922e58d9f40a8596873846872c32))
* **desktop:** make the cards of all tools equally high ([83511f0](https://github.com/opensome/some/commit/83511f0bc6053c056f882c10fdb4950e3711ddf9))
* **desktop:** pick folders, texts and copied things to send ([771cc4a](https://github.com/opensome/some/commit/771cc4a56b0260ba27616f932a7398e140732294))
* **desktop:** put music recognition and file transfer first in Tools ([c47dac6](https://github.com/opensome/some/commit/c47dac665f2df3fedabc4e44b51d48b13f52cd6f))
* **desktop:** show each transfer on a page of its own ([5cb91e4](https://github.com/opensome/some/commit/5cb91e4e7f57c9d9528ae20cd4f03fa247443c6d))
* **desktop:** show where files go once they are dragged into the window ([5db78b8](https://github.com/opensome/some/commit/5db78b865de8a8d666be108ed59616541c53cd0a))
* **desktop:** split the page of a song's details into two cards ([0bca410](https://github.com/opensome/some/commit/0bca4103d927d38463893dd07fed2a08c25636c8))
* **desktop:** take the sound out of a video, or remove it ([1382cf8](https://github.com/opensome/some/commit/1382cf8ee78f638498ddfdaa3209f9798f88ee80))
* **desktop:** tell where others reach this computer ([7cc18b9](https://github.com/opensome/some/commit/7cc18b9ed3c50159b442a461382ca5df7aec0662))
* exchange texts with devices nearby ([89e4130](https://github.com/opensome/some/commit/89e4130961b5bd92ae79c2dc494946022615ebfa))
* **mobile:** make the cards of all tools equally high ([5b9027e](https://github.com/opensome/some/commit/5b9027ec3e196ee66c7d1a2a033cf24a97ab8c73))
* **mobile:** pick folders, media, texts and copied things to send ([e4dd40f](https://github.com/opensome/some/commit/e4dd40f59aedc14914eddeed973f6e0679960ab0))
* **mobile:** show each transfer on a page of its own ([bd80311](https://github.com/opensome/some/commit/bd8031163462de9b7f9d1147b91006941b86b55c))
* receive folders from devices nearby ([e6ba9aa](https://github.com/opensome/some/commit/e6ba9aae563733fcb340dd2bd01323d02e948f76))
* tidy the media tools' pages, close an open file, and save a cover ([24d24a4](https://github.com/opensome/some/commit/24d24a4d5275c2d5ce1ef0d4a1c59ef4ad7e0d15))


### Bug Fixes

* **core:** count the channels of Dolby sound in MP4 files ([b85f837](https://github.com/opensome/some/commit/b85f837a2ed23d1f807b4c50df4d5e43ed2801a7))
* **core:** make an error of what damaged tags do to lofty ([dc49587](https://github.com/opensome/some/commit/dc49587328de1597a57604a3804a88e327919cca))
* **desktop:** lay the interface out from left to right in every language ([c4385fd](https://github.com/opensome/some/commit/c4385fd297fc7a75e758b9df6b04021734eb6e67))
* **desktop:** measure a page's height at the size of the text ([60515e1](https://github.com/opensome/some/commit/60515e1910ac7bc83bae003cf840455bc887c3db))
* **desktop:** show no scrollbar on a page that fits ([14e1c45](https://github.com/opensome/some/commit/14e1c4556242ccd17b36e1dcfdda336adce4aa6d))
* **desktop:** take files that are dropped after a key was pressed ([4a98f6d](https://github.com/opensome/some/commit/4a98f6d60655f7a2c4b7b88cd097b4ddc36e6c2d))
* **desktop:** take files that are dropped on a tool's button ([f0f7b1a](https://github.com/opensome/some/commit/f0f7b1ac0e362f26faa15f8be06ea4b4b4b70a00))


### Performance

* **core:** write media files in larger pieces ([16dcd0d](https://github.com/opensome/some/commit/16dcd0d6890322ba2648688f7b34cfaa2941f1e5))


### Refactoring

* **i18n:** keep a text that only the desktop has with the desktop's ([85ae38a](https://github.com/opensome/some/commit/85ae38af8c842713ab618bb068d107ca3afa9e44))
* **i18n:** name two texts so that every tool can use them ([eaae592](https://github.com/opensome/some/commit/eaae5921d5250c43b9c254b56cc7e7692a68f12d))
* **i18n:** share the name of the player's position ([1b3e3d0](https://github.com/opensome/some/commit/1b3e3d063b4893cf731e7d6ec03eb17f843b850d))

## [0.3.0](https://github.com/opensome/some/compare/desktop-v0.2.0...desktop-v0.3.0) (2026-12-25)


### Features

* add a Tools tab, and file transfer between devices ([ee939f1](https://github.com/opensome/some/commit/ee939f1f4e45271e2a06eccabdc0877861b5f8cf))
* **core:** exchange files with the devices nearby ([b324fd9](https://github.com/opensome/some/commit/b324fd9c03a1b463fc42a81bda432f56071a2b73))
* **core:** look for devices at every address when asked to ([9edaf4d](https://github.com/opensome/some/commit/9edaf4dc4233406c16fe1c4ea4dba6d87ad25423))
* **core:** recognize songs by their sound ([c66dc84](https://github.com/opensome/some/commit/c66dc84694b8c77d504b2e1b4e5e7522bade66b2))
* **desktop:** add a Tools page, with music recognition as its first tool ([46cd0c9](https://github.com/opensome/some/commit/46cd0c9d8c7b3e7f3813246a6ded709d1bc8271c))
* **desktop:** bring back the design of song recognition ([e76a195](https://github.com/opensome/some/commit/e76a1951efe26bdb4689f78dc94123305af30a36))
* **desktop:** keep videos playing while their quality changes ([2f7fbd7](https://github.com/opensome/some/commit/2f7fbd74328f41c9b3e57afa89aa2050216b31c0))
* **desktop:** recognize the song playing in the room ([c941cd9](https://github.com/opensome/some/commit/c941cd9d543b095c3b89b2a012b0ea526d4a388d))
* **desktop:** refresh the devices nearby, and clear the picked files with a cross ([eeb4cec](https://github.com/opensome/some/commit/eeb4cec2f3e5317c865e2feeeba26569233dd9bd))
* **desktop:** send files to the devices nearby, and receive theirs ([08d0367](https://github.com/opensome/some/commit/08d036753512b09277285e5f04bdcd47a644d7ed))
* keep videos playing while their quality changes ([a028000](https://github.com/opensome/some/commit/a028000719fd87c363826405b4b9cf57d0a5648f))
* recognize songs in both apps through the shared core ([f57a3a1](https://github.com/opensome/some/commit/f57a3a1f887ecff62942b7b73088453a62e29758))


### Bug Fixes

* **core:** find a device again that couldn't be reached for a while ([ab25dd4](https://github.com/opensome/some/commit/ab25dd4bee5eb5c009f56be8f51a0f3caa6de2f5))
* **core:** name the qualities of wide videos as YouTube does ([dbf44d6](https://github.com/opensome/some/commit/dbf44d6a9104ea06cb984334deca4f565d1d16f1))
* **core:** say that there is no network when its interface is off ([3cdaa18](https://github.com/opensome/some/commit/3cdaa187fd00b340d3de05f8110e70e170e4dbc6))
* **core:** tell a transfer that broke off from one that is done ([af9bb3c](https://github.com/opensome/some/commit/af9bb3c0e8e377651f10e18fb06b0805ab1498ef))
* **desktop:** align the create playlist card with the cards beside it ([b231bfd](https://github.com/opensome/some/commit/b231bfdd35451a34ce7464a0e1850eb24b4efdb1))
* **desktop:** center empty, failed, and loading states on their page ([7063643](https://github.com/opensome/some/commit/7063643de0406d71eda08c450ff9ee1bae8d6acb))
* **desktop:** look for media in the user's own folders too ([b5f9399](https://github.com/opensome/some/commit/b5f9399a8f74241ee714018be4c9b599c67a60bf))
* **desktop:** show the whole shadow of the buttons beside a list ([2ed7dd8](https://github.com/opensome/some/commit/2ed7dd8ea5764aca817a59a0f9512762410bc466))


### Performance

* **desktop:** keep the shaders videos are drawn with ([9375425](https://github.com/opensome/some/commit/93754253437497ac92b76dc817b44caf18632345))


### Refactoring

* **desktop:** build what only the pictures need for them alone ([c2d8ed4](https://github.com/opensome/some/commit/c2d8ed4fad6db03bbacfc1b4fe3b9c3a426ec3db))
* **desktop:** keep an mpv together with what draws it ([f190c36](https://github.com/opensome/some/commit/f190c36ee12388be3f8b345ba56fc89c17288766))
* **desktop:** keep the texts only this app has in its folder ([6ff573b](https://github.com/opensome/some/commit/6ff573bac424ea96dfb4e4cba9521445b3f70626))
* **desktop:** let a page switch between other sides than Video and Music ([b0f5b9c](https://github.com/opensome/some/commit/b0f5b9c278c493383d9d6263039be69165495bce))
* **desktop:** take the texts from the shared folder ([bc0de6e](https://github.com/opensome/some/commit/bc0de6e06b89460072aae197a3c82c7542e6bd7b))
* **desktop:** write numbers and ages with Windows' ICU ([585f940](https://github.com/opensome/some/commit/585f940617d8a6df750647f1e5e69555970a9f01))
* keep only the shared texts in i18n ([59e8fc3](https://github.com/opensome/some/commit/59e8fc3648ca58fecc1c4089a62174cce51dc292))
* share the texts of both apps ([461d233](https://github.com/opensome/some/commit/461d233e1edaeba40b90b17dcfecf6f33bb1de37))

## [0.2.0](https://github.com/opensome/some/compare/desktop-v0.1.0...desktop-v0.2.0) (2026-12-24)


### Features

* **core:** find a channel by any of its addresses ([6906ad5](https://github.com/opensome/some/commit/6906ad58cda7a1b50bef376af7ea449a59229612))
* **core:** go on with a download that was cut short ([ca14cba](https://github.com/opensome/some/commit/ca14cba34e10f8572544fc486090733c1e3ff02e))
* **core:** keep what YouTube Music says of videos and best matches ([170488c](https://github.com/opensome/some/commit/170488c9ac92271610db0cccf3ff45a6006afc7c))
* **core:** open a stream without reading its tracks ([da383e8](https://github.com/opensome/some/commit/da383e8d3a635e18532e275793f7a32ff848d170))
* **core:** open the mixes YouTube makes from a video ([ef2e04b](https://github.com/opensome/some/commit/ef2e04b047bcd40521b6224a1750a34d49ab4de0))
* **core:** reach YouTube outside of Windows ([ae5fc7c](https://github.com/opensome/some/commit/ae5fc7cf433f384b36756549814f5a6d622f5f96))
* share one YouTube core between both apps ([e4d4a47](https://github.com/opensome/some/commit/e4d4a470a1b22d4dcea3374fab4c5b7c6ddc75fe))


### Bug Fixes

* **core:** link videos by several channels to the first of them ([40c37db](https://github.com/opensome/some/commit/40c37dbacce83e150bbfc67e3e19d59b23c28557))


### Refactoring

* move the core out of the desktop app ([228b66d](https://github.com/opensome/some/commit/228b66dca7e70dc13ef8d6ce85d88cfd58056b3a))

## 0.1.0 (2026-12-23)


### Features

* add the adaptive app shell ([765b79f](https://github.com/opensome/some/commit/765b79f2dfb7661549b66de0dc749ee88dfeeb51))
* add the design tokens, theme and example content ([7c5b512](https://github.com/opensome/some/commit/7c5b512e9c19e29b56fb48b72c86ed0a1cbc84fe))
* add the shared material components ([170c277](https://github.com/opensome/some/commit/170c2777e34c2f7209baec8ff865bbb34ebf06f7))
* **assistant:** add the assistant panel ([792c5b1](https://github.com/opensome/some/commit/792c5b17b622e5cae11e0e200b11e85b9d4443d0))
* center the section switcher over the page ([966ecc3](https://github.com/opensome/some/commit/966ecc3bc66d80ad3f71cc4c4e0756273759af3e))
* **collection:** add the collection, playlist and artist pages ([4e1e42b](https://github.com/opensome/some/commit/4e1e42bfffd537b34342e13a81410839fad5bd89))
* **core:** ask SponsorBlock what to skip ([209d17f](https://github.com/opensome/some/commit/209d17f5e211eb1c30d78bcae287621c010a5116))
* **core:** ask YouTube's InnerTube ([cf7cd54](https://github.com/opensome/some/commit/cf7cd544c2a5807717517a3e08739af548b4b77f))
* **core:** describe songs, albums, and artists, and files on the computer ([55ecb76](https://github.com/opensome/some/commit/55ecb76d4485cb75b38266c10d83a32d0a77707d))
* **core:** get a video's subtitles ([bbe42cd](https://github.com/opensome/some/commit/bbe42cd68ca4bcc2f4831316dfd197b3c5950520))
* **core:** get what the player needs for a video ([b8e8022](https://github.com/opensome/some/commit/b8e802235dbd25ee2496cb44bc6c4f15f33fcb66))
* **core:** get YouTube Music's queues ([b7849f2](https://github.com/opensome/some/commit/b7849f287ec4898f64e0bfae32dc66f4a3c0f559))
* **core:** keep fetched files on the disk ([b3deaa2](https://github.com/opensome/some/commit/b3deaa2c2d84939c144c341dd390c3c1c2ad03dd))
* **core:** keep only the kind of results a search is for ([9e26167](https://github.com/opensome/some/commit/9e261676cb42a6dec7fe21fab02ff539cdbd6e40))
* **core:** keep what the user has in files ([cd8ac18](https://github.com/opensome/some/commit/cd8ac1895437a2fba72dafe60fecd42d14f777ff))
* **core:** read and write lists of subscriptions ([d4b10a6](https://github.com/opensome/some/commit/d4b10a618506517aa687e082b146a9e6c0482ee5))
* **core:** read artists and the home page of music ([3f76966](https://github.com/opensome/some/commit/3f769664f7900ef179446214b5fd084ea97b8338))
* **core:** read channels, playlists, and live streams ([2018ea0](https://github.com/opensome/some/commit/2018ea02bf0ddee3d67b439015a0ce87b9e0cfe6))
* **core:** read the feeds of channels ([75faa72](https://github.com/opensome/some/commit/75faa72f403bce47fa4364322dd3227f9c8d8632))
* **core:** read the tags of audio files ([f480bb5](https://github.com/opensome/some/commit/f480bb5c17d52392879a70c132f7f21ad9b7ccd7))
* **core:** read what channels uploaded from their lists ([3ba84de](https://github.com/opensome/some/commit/3ba84de7a5d51596c9acc35b3cff09b02586891a))
* **core:** save videos and songs ([3366d5e](https://github.com/opensome/some/commit/3366d5eac72e736a40525aa9f73bb3879a60df8e))
* **core:** search YouTube and suggest searches ([39d182c](https://github.com/opensome/some/commit/39d182c1b27e33240bc763e12d16be87743ba6a7))
* **core:** search YouTube Music ([d5c4f2f](https://github.com/opensome/some/commit/d5c4f2ff980ac14613da8e0e9b4543178c0f2965))
* **core:** turn the parts of a stream into an MP4 file ([6b779b5](https://github.com/opensome/some/commit/6b779b5111aca488c3a46c23260467a5ab8f2c81))
* **core:** write the tags of songs ([807cfec](https://github.com/opensome/some/commit/807cfecd320da8ed3a2b2c0adaef4580792bb7a3))
* cut the logo out of a transparent icon ([6e0d103](https://github.com/opensome/some/commit/6e0d1031bf9390403f1bd429b9f3b0ed5a38c9cc))
* delete files from the computer ([040aa80](https://github.com/opensome/some/commit/040aa805560d8e8770e070ee642a96c65dab6a17))
* download songs and videos ([147fcd2](https://github.com/opensome/some/commit/147fcd2d4704e310038f6aea35d068593989371a))
* fetch pictures and prepare them for the size they are drawn in ([e0498d4](https://github.com/opensome/some/commit/e0498d48caca90f518384e91dee37b8db1d399e0))
* fill the window with a video by a pinch ([a606f5e](https://github.com/opensome/some/commit/a606f5e990c0c4477f4f2a92bb02ff7808d44c35))
* give the program its icon ([4b1c75f](https://github.com/opensome/some/commit/4b1c75f09947313a6f2ed51c03b184570de9dc96))
* give video cards a ground in a narrow window ([95f2214](https://github.com/opensome/some/commit/95f22141e747118db5775c2353303a004992f19e))
* **home:** add the video and music pages ([a59ad97](https://github.com/opensome/some/commit/a59ad97f7451f7602f4bd9134ceccffb00a9b5b9))
* keep likes, playlists, and what is saved ([6e2e2d5](https://github.com/opensome/some/commit/6e2e2d5ade9a44f8a0315b644f5655ffcb24ea34))
* lay the app out for desktop windows ([03e1219](https://github.com/opensome/some/commit/03e121915e9f43025291153d52a2c232dd1e3974))
* **library:** add the library pages ([fa749f4](https://github.com/opensome/some/commit/fa749f474d0ff08e0ddc5bef066bfe6e82f81a92))
* list a channel's videos in rows in a narrow window ([6481635](https://github.com/opensome/some/commit/648163513a8572dff4dbd292abcc7509cdba2ae2))
* list subscriptions in one group in a narrow window ([d196d03](https://github.com/opensome/some/commit/d196d03709fd0329287c07d2cf51e4a72e901738))
* list the music and the videos on the computer ([40a5dd1](https://github.com/opensome/some/commit/40a5dd1361e04a989854ecafe6011aac4dad8c08))
* match the screens to the mobile app ([5a22db5](https://github.com/opensome/some/commit/5a22db51cc902bd81237d9958af37141bde207c9))
* name sound tracks and subtitles in the app's language ([f867fb5](https://github.com/opensome/some/commit/f867fb524889f0d7520e759d11d3875815fdb322))
* open and play playlists of videos ([ec460cc](https://github.com/opensome/some/commit/ec460cc0f2355386c922c4f68f1a363d7bfc230f))
* open artists and albums ([45ba8c3](https://github.com/opensome/some/commit/45ba8c33965434346d8e636e56e2a294f311d349))
* open channels with their lists ([c0d1e20](https://github.com/opensome/some/commit/c0d1e2055617124640bb880fc29820e2658e45a9))
* open the home page of music as it was last time ([bdc8b3e](https://github.com/opensome/some/commit/bdc8b3e7ca7572b290f6995d77a22e79a467f3e8))
* outline the icon so it reads on any taskbar ([d0ed234](https://github.com/opensome/some/commit/d0ed23426788f6588ee3cdf6600ee7f82c5bd7ee))
* pick the sound and the subtitles in local videos ([7d0310f](https://github.com/opensome/some/commit/7d0310f11894d5d3c3ffd1beba10e33010bb1923))
* play music and what comes after it ([47e72db](https://github.com/opensome/some/commit/47e72db3694810139123ef1a8694587c9ba14e33))
* play sound and video with libmpv ([ff7aeca](https://github.com/opensome/some/commit/ff7aeca7a8cbc30a3b8a6a0e2b846b89c6213bab))
* play videos on the full screen and refresh pages by a button ([3edd1c8](https://github.com/opensome/some/commit/3edd1c867de83aa6c72ca1be6b6c93d72cdd7b5b))
* play YouTube videos ([bc664c8](https://github.com/opensome/some/commit/bc664c8af90cb4ca6f0023349da5b25b283fac20))
* **player:** add the music, video and shorts players ([aa0b0b1](https://github.com/opensome/some/commit/aa0b0b1fa10cbd4469033671582dd7926c4509db))
* put the app's name first in the title bar ([2099126](https://github.com/opensome/some/commit/209912605c3f31ed033e96fde8891eaaaba63658))
* refresh the open page ([dbab341](https://github.com/opensome/some/commit/dbab3411dda24ee11da78cf1f826086fb0243d2b))
* remember the order and the layout of each list ([56ef79b](https://github.com/opensome/some/commit/56ef79b9a07b628f864922bb456dee2205b76bc7))
* remember the settings ([4b05804](https://github.com/opensome/some/commit/4b05804dc29379ebc8c0bfa8ca6d50aca80485b5))
* say when only what is loaded is selected ([427d415](https://github.com/opensome/some/commit/427d4156d4f8016be823d08d83a031fb20ebb411))
* scroll from one Short to the next ([e5db7c1](https://github.com/opensome/some/commit/e5db7c1d8f43d25d9aafe193a2122a711abf127b))
* search YouTube ([5e03947](https://github.com/opensome/some/commit/5e03947afa41c9f06a43c1186d825fbe99ca12eb))
* search YouTube Music ([3ef7ded](https://github.com/opensome/some/commit/3ef7dedda49aefc3b890d46e26aa66e71bfbf80f))
* **search:** add search with its results ([5969085](https://github.com/opensome/some/commit/59690853025d9552ecd89704b4270e0d78768ea2))
* **settings:** add the settings page and dialogs ([0160ae4](https://github.com/opensome/some/commit/0160ae4bca150c021ca52047418031bbb800e3f4))
* share albums and playlists of songs ([0b6f1c4](https://github.com/opensome/some/commit/0b6f1c4ee3b972a7a69e8a0917422bfbf367589e))
* share links ([5aee518](https://github.com/opensome/some/commit/5aee518f04b65c992c2bd3d125ae2d949b425b78))
* share the files of what is on the computer ([eccfc5a](https://github.com/opensome/some/commit/eccfc5aad699a746473c6292ff4f28406b5b9014))
* show how far a video is loaded ([a6e4489](https://github.com/opensome/some/commit/a6e4489cac36270ac789a948bcae392fdc140d0a))
* show subtitles as on the phone ([0304214](https://github.com/opensome/some/commit/0304214fb609dabaf09e22dca71a50152c93477e))
* show symbols in place of missing pictures ([7cb2a40](https://github.com/opensome/some/commit/7cb2a40562e3da7d78bf9b01aa9ff1c575c8f71f))
* show the home page of YouTube Music ([787116e](https://github.com/opensome/some/commit/787116ea940e3434808fed34f8cee795df9267bb))
* show what is live on Home ([40e3fb9](https://github.com/opensome/some/commit/40e3fb956aabdbb2b7b440ff648901529b5842da))
* show what plays in Windows' media controls ([ac53adb](https://github.com/opensome/some/commit/ac53adba92d6218bf3e1ef4e856b8922184c53de))
* skip what SponsorBlock marks ([7d283f3](https://github.com/opensome/some/commit/7d283f3ee6c4b4f992184102b264cc2b471c04c1))
* speak Turkish ([f1dc6f1](https://github.com/opensome/some/commit/f1dc6f1dae07da19a3b9852733737981e39da43b))
* start videos in the picked quality ([746b6e8](https://github.com/opensome/some/commit/746b6e8256abe5aa0ce2f3d838447d94deeb158e))
* subscribe to channels and show what they uploaded last ([a8755ee](https://github.com/opensome/some/commit/a8755eecc5bc2d8369cad291488d506dd617d3a4))
* **subscriptions:** add the subscriptions and channel pages ([15f3aae](https://github.com/opensome/some/commit/15f3aae6b61348d74c7777ec90ffd61a2416f08a))
* take the thumbnails Windows can't make with mpv ([1219031](https://github.com/opensome/some/commit/12190311a551af1b2de795c569c161fcbc010376))


### Bug Fixes

* blur the cover itself behind a page ([c863ead](https://github.com/opensome/some/commit/c863eadae981d71603f227b63a00015e6022724b))
* center detail pages on narrow windows and keep their buttons together ([b9d617c](https://github.com/opensome/some/commit/b9d617c45ebc945ff5bf953348c653fbfa852dc6))
* center the artist page on narrow windows ([4320c02](https://github.com/opensome/some/commit/4320c02af1082806b53de7d9bb864f6c76e3af22))
* close the queue when its room or its music is gone ([cf7c657](https://github.com/opensome/some/commit/cf7c6576191ac2322405cb78efd6845b4841df43))
* come back to a tab as it was left ([251c24b](https://github.com/opensome/some/commit/251c24b51c71feef8cb16c5a1d8a406232d42638))
* **core:** keep a picture two windows fetch at once ([bbdc4ff](https://github.com/opensome/some/commit/bbdc4ffc227a144264cf79a58ff016ed4fe0aa1e))
* **core:** tell how large a storyboard's last page is ([d3256bd](https://github.com/opensome/some/commit/d3256bd0df12e3d679e57d96333ad6b9db9c68bb))
* draw the seek bar over a video in colors that show in the light theme ([47566e6](https://github.com/opensome/some/commit/47566e67184b69f1ef52c310a0b0c32c5a0d9d0c))
* fetch covers in the size they are drawn in ([300e017](https://github.com/opensome/some/commit/300e0174c34ed51d21754b4a413bd72a8a94b258))
* float the queue over the page in narrower windows ([25642c1](https://github.com/opensome/some/commit/25642c1eec3619dbf7e47dec7007e3de66c908b1))
* give past searches room in a narrow window ([fb5a4c1](https://github.com/opensome/some/commit/fb5a4c12fcad6451330eb90959b6866ea4391ac6))
* give the download button and the selection toolbar a ground of their own ([601aa7f](https://github.com/opensome/some/commit/601aa7f229cd5a69a43e9811e561407c7e5acbf3))
* hide the list under the search while it is empty ([0fb5cb0](https://github.com/opensome/some/commit/0fb5cb0b4a39a58cf6507bd366692262bb3f82bf))
* keep a selection in step with its list ([ceda62e](https://github.com/opensome/some/commit/ceda62ea169e385a6158e8108358a7ffac08b573))
* keep a song list's columns straight ([29b5989](https://github.com/opensome/some/commit/29b59895b9f8159c1fe7fafa1403ca8a2b7677df))
* keep a video's buttons in a short window ([72927f9](https://github.com/opensome/some/commit/72927f945799f51d4fda7c2f3b4ef220eb630702))
* keep cards under the rail or the queue from answering the pointer ([da7c845](https://github.com/opensome/some/commit/da7c8459090f8e24ba7056ff361eef0497ab440b))
* keep covers' icons clear of badges and options' details readable ([584c39f](https://github.com/opensome/some/commit/584c39f4c8bf7317e401d00f45ac7322c3f89fa6))
* keep input colours in step with the theme ([c8a8593](https://github.com/opensome/some/commit/c8a859378307b9b8547dc4a354d6078a579834c3))
* keep menus and shelf buttons while the pointer moves onto them ([eb56ff6](https://github.com/opensome/some/commit/eb56ff6d24d8d660b6739d97e099bf1dd87b7274))
* keep Subscribe beside the channel's name in narrow windows ([af6e857](https://github.com/opensome/some/commit/af6e857946a8dd46261c0e25a4c4899f96f55952))
* keep the buttons over a video readable ([0ceff03](https://github.com/opensome/some/commit/0ceff03ee2b32a5da1ff5ef87c7fc2eda0f5d9cb))
* keep the page still while the rail over it closes ([e5c7078](https://github.com/opensome/some/commit/e5c707898dd73446a25bc93658b795133037970c))
* keep the player from overflowing a short window ([28ebc42](https://github.com/opensome/some/commit/28ebc420ccf39fbc6e44a92a8f7c6dd5cf02cddd))
* keep the selection toolbar off the list it is about ([29a6c4c](https://github.com/opensome/some/commit/29a6c4c6ae8e8f0574c1051d21bdfe4c83ed46d0))
* keep the skipped notice in one place while the window resizes ([25d151a](https://github.com/opensome/some/commit/25d151a7cef2a47d5f0e20f9f0fcd1697e46c424))
* keep the window buttons readable over a video's panel ([22c8a74](https://github.com/opensome/some/commit/22c8a743c271a8e4127420130fce2f6d21aa4144))
* keep what is selected online when files are found ([f34b76f](https://github.com/opensome/some/commit/f34b76f07a92dc267e7391eb7654bada4a385375))
* let the buttons over a narrow window's video be pressed ([a076191](https://github.com/opensome/some/commit/a07619102e220c280c40639abadf64bf58827a16))
* light rows up as soon as the pointer is over them ([6e2db2e](https://github.com/opensome/some/commit/6e2db2e1f5936a60cdc27782a25abcd93f6d858d))
* line the channel tabs up with the page ([bb777e2](https://github.com/opensome/some/commit/bb777e20106c131add9e7cf28879c4225e1dfbbd))
* load large subscription lists, hide the empty search panel, and play videos on the full screen ([fe5255c](https://github.com/opensome/some/commit/fe5255c3cbbbb628996f10a123d8bd8daf9c270b))
* load subscriptions whose feeds YouTube refuses ([eb0183f](https://github.com/opensome/some/commit/eb0183f16057955a9aac6de9560b3a575d1cc263))
* mark picked menu items in the app's own colour ([7c6a46f](https://github.com/opensome/some/commit/7c6a46f3afc014ccc8cd5dbea1f2b6aa70c58579))
* name every icon button in a tooltip ([12cc48e](https://github.com/opensome/some/commit/12cc48ea053867b0980526d6ef2e1934d9f1eab5))
* **navigation:** give the open rail's items one width ([f106d6d](https://github.com/opensome/some/commit/f106d6d834f3e8ce224364adc703ee4abe1dfb7f))
* offer to save the playlists of others instead of removing them ([d10cffd](https://github.com/opensome/some/commit/d10cffd9225aaef1aec68c49efdc2a4f314810bd))
* only name a channel without a picture ([718831b](https://github.com/opensome/some/commit/718831b3a3fb70021f5495d538de819a1cc6f74e))
* open a live stream where it plays ([a298192](https://github.com/opensome/some/commit/a298192c0140f17407d45168b6d81f1d41e5c49e))
* open the artist from the player of a narrow window ([e794e60](https://github.com/opensome/some/commit/e794e60e5a99b27b0dc8a0613bf4928f3a997c05))
* open the chapters beside the video where there is room ([746c68a](https://github.com/opensome/some/commit/746c68a1ad529cfe80cae61df5eec1a5ffdbf6b4))
* open the video options in full over a small video ([4eeca37](https://github.com/opensome/some/commit/4eeca37db66ff8a7dc79b90b1643fbc3512de34d))
* order what is by the same artist or channel by title ([45d5f25](https://github.com/opensome/some/commit/45d5f25399c614d070424342bc4a11b253913c91))
* put a video's views and date under its title ([03caf80](https://github.com/opensome/some/commit/03caf8007d8e8d0af9b6d6fc00e9880142e9dd83))
* put the buttons under the channel beside a small video ([c1f4350](https://github.com/opensome/some/commit/c1f43505cffc7faf2183797dd54a385653eb18e4))
* refresh lists that failed to load ([4b9647c](https://github.com/opensome/some/commit/4b9647c1830511f197a3823beb977bcfcf624b8a))
* say what was skipped above the end of the seek bar ([1ccb9c6](https://github.com/opensome/some/commit/1ccb9c69c5abf518135908b36baa60972d6acd81))
* show at least two cards in a row of a narrow grid ([08a8f7e](https://github.com/opensome/some/commit/08a8f7e981eae0a13c6573261d794b244b0cb875))
* size the navigation rail by the window instead of laying it over the page ([12e6c9e](https://github.com/opensome/some/commit/12e6c9e88d1fea1a2ce36b3d6fbb561b8eb45f56))
* smooth scrolling, draggable shelves, and going back ([1453fcd](https://github.com/opensome/some/commit/1453fcdbad6b66d2cdb57205b1dcffb62784e128))


### Performance

* draw long lists only where they show ([c7b59a5](https://github.com/opensome/some/commit/c7b59a50d2fe4c870676df4c3fac91f878f33ac8))
* prepare pictures and colours outside the frame ([e240ab9](https://github.com/opensome/some/commit/e240ab960a450d3721ba157f8cdf02dd4639bb56))


### Refactoring

* **core:** let every list share a page ([de0f829](https://github.com/opensome/some/commit/de0f8290ebedda74a30c037158dda91b6a569323))
* **core:** let playlists be kept ([88d9e59](https://github.com/opensome/some/commit/88d9e593c5899d030c78c1c93c3a4314ef747770))
* **core:** read lists of subscriptions without loading the zip ([55844b4](https://github.com/opensome/some/commit/55844b42eaeb203c406182a3eb78404a12f0166a))
* generate the icons of both apps with one script ([7e9cadf](https://github.com/opensome/some/commit/7e9cadfdd15c3f731e6c5ef310632679e8c957c6))
* let the lists carry what they show ([4a299d8](https://github.com/opensome/some/commit/4a299d88a4a9f5dda12211939f7cbb5f7feb6f35))
* remove song recognition ([e71f84d](https://github.com/opensome/some/commit/e71f84d74a6768af468fbaf4a68bdeb06dcaf0bf))
* remove the assistant ([176c0c6](https://github.com/opensome/some/commit/176c0c63f62b164a790e42e1fd8d0c043a2c16cd))
* round each corner of a picture by itself ([0fd31de](https://github.com/opensome/some/commit/0fd31de452dcdd14492bd931f0947a7bdd148294))
* share the waits between tries ([6b91007](https://github.com/opensome/some/commit/6b910078cdfb46ccc8b2f4de065817ee0f0d69ec))
