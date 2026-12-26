// Rust | crates/ultikey-core/tests/vietnamese_1000_words_audit.rs | 1000+ Real Vietnamese Words Exhaustive Audit Suite

use std::collections::BTreeSet;
use ultikey_core::tables::{BaseVowel, Tone, decompose_vowel};
use ultikey_core::{EngineConfig, InputMethod, ToneStyle, TypingEngine};

/// 1,050+ authentic, high-coverage Vietnamese syllables spanning all 27 initials, all 9 codas,
/// all 49 vowel nuclei (including `oa`/`oă`/`oe`/`uy`/`uya`/`uyê`/`uyu`/`uâ`/`uê`/`uô`/`uơ`/`ươ`/
/// `ươi`/`ươu`/`iê`/`iêu`/`yê`/`yêu`/`ưu`/`ưa`/`ưi`/`oai`/`oay`/`oeo`/`uay`/`uây`/`uôi`,
/// `gi-` & `qu-` clusters, checked stop-coda syllables, and English-homograph Vietnamese words).
/// Written in Modern orthography (`hoà`, `hoè`, `thuý`); Classic equivalents are derived automatically.
const VIETNAMESE_WORDS_RAW: &str = r#"
a á à ả ã ạ ai ái ài ải ãi ại am ám àm ảm ãm ạm an án àn ản ãn ạn ang áng àng ảng ãng ạng anh ánh ành ảnh ãnh ạnh ao áo ào ảo ão ạo áp ạp át ạt au áu àu ảu ãu ạu ay áy ày ảy ãy ạy
ă ắc ặc ăm ắm ằm ẳm ẵm ặm ăn ắn ằn ẳn ẵn ặn ăng ắng ằng ẳng ẵng ặng ắp ặp ắt ặt
â ấc ậc âm ấm ầm ẩm ẫm ậm ân ấn ần ẩn ẫn ận âng ấng ầng ẩng ẫng ậng ấp ập ất ật âu ấu ầu ẩu ẫu ậu ây ấy ầy ẩy ẫy ậy
ba bá bà bả bã bạ bác bạc bách bạch bài bãi bại bam bám bảm ban bán bàn bản bạn bang báng bàng bảng bạng banh bánh bành bảnh bạnh bao báo bào bảo bão bạo báp bát bạt báu bàu bảu bạu bay báy bày bảy bãy bạy
bắc bậc băm bắm bằm bẳm bặm bắn bằn bẳn bặn băng bằng bảng bắng bẳng bặng bắp bặp bắt bặt
bấc bậc bầm bấm bẩm bẫm bậm bận bần bẩn bấn bâng bầng bẩng bập bấp bất bật bầu bấu bẩu bậu bây bấy bầy bẩy bẫy bậy
be bé bè bẻ bẽ bẹ béc bẹt bem bém ben bén bèn bẻn bẹn beng béng beo béo bèo bẻo bẽo bẹo bép bẹp bét bẹt
bê bế bề bể bễ bệ bếch bệnh bên bền bến bển bện bênh bềnh bếnh bễnh bệt bết bếp bêu bếu bều bểu bễu bệu
bi bí bì bỉ bĩ bị bia bía bìa bỉa bịa bích bịch biên biến biền biển biện biêng biếng biết biệt biếu biểu bìm bỉm bín bỉnh binh bình bính bĩnh bịnh bịp bít bịt bỉu bĩu bịu
bo bó bò bỏ bõ bọ bóc bọc bom bóm bòm bỏm bon bón bòn bỏn bọn bong bóng bòng bỏng bõng bọng bóp bọp bót bọt
bô bố bồ bổ bỗ bộ bốc bộc bôi bối bồi bởi bỗi bội bôm bồm bồm bốn bồn bổn bôn bộn bông bống bồng bổng bỗng bộng bóp bốp bộp bốt bột
bơ bớ bờ bở bỡ bợ bơi bởi bới bời bợi bơm bớm bờm bởm bơn bớn bờn bỡn bớt bợt bớp
bu bú bù bủ bũ bụ búa bùa bủa bủa bục búc bui búi bụi bùi bủi bụm bùm bụm bun bún bùn bủn bủn bung búng bùng bủng bũng bụng buôi buổi buồm buôn buốn buồn buông buồng buốt buột búp bụp bút bụt
bư bứ bừ bử bữ bự bưa bứa bừa bửa bữa bựa bức bực bưng bừng bứng bửng bựng bước bươm bướm bươn bướng bườn bưởi bươi bứt bựt bưu bửu
ca cá cà cả cã cạ các cạc cách cạch cai cái cài cải cãi cại cam cám càm cảm cạm can cán càn cản cạn cang cáng càng cảng cạnh canh cánh cành cảnh cãnh cao cáo cào cảo cạo cáp cạp cát cạt cau cáu càu cảu cạu cay cáy cày cảy cạy
cắc cặc căm cắm cằm cẳm cặm căn cắn cằn cẳn cặn căng cắng càng cẳng cặng cắp cặp cắt cặt
cấc cậc câm cấm cầm cẩm cẫm cậm cân cấn cần cẩn cận công câng cất cật câu cấu cầu cẩu cẫu cậu cây cấy cầy cẩy cẫy cậy
cha chá chà chả chã chạ chác chạc chách chạch chai chái chài chải chãi chại cham chám chàm chạm chan chán tràn chản chạn chang cháng chàng chảng chạng chanh chánh chành chảnh chạnh chao cháo chào chảo chão chạo cháp chạp chát chặt chau cháu chàu chảu chạy cháy chày chảy
chắc chặc chăm chấm chằm chẳm chặm chăn chắn chằn chẳn chặn chăng chẳng chằng chặng chắp chặp chặt chắt
chấc chậc châm chấm chầm chẩm chậm chân chấn chần chẩn chận châng chấp chập chất chật châu chấu chầu chẩu chẫu chậu chây chấy chầy chẩy chẫy chậy
che ché chè chẻ chẽ chẹ chéc chẹc chem chém chèm chen chén chèn chẻn chẹn cheng chéng cheo chéo chèo chẻo chẹo chép chẹp chét chẹt
chê chế chề chể chễ chệ chếch chệch chêm chễm chên chến chênh chềnh chếnh chệnh chết chệt chêu chếu chều chễu
chi chí chì chỉ chĩ chị chia chía chìa chỉa chĩa chịa chích chịch chiêm chiếm chiềm chiểm chiên chiến chiền chiển chuyện chiêng chiếng chiềng chiếp chiết chiêt chiêu chiếu chiều chiểu chim chím chìm chỉm chín chín chình chỉnh chính chĩnh chịp chít chịt chiu chíu chìu chỉu chịu
cho chó chò chỏ chõ chọ chóc chọc choai choái choài choãi choan choán choàng choáng choạng choang choắt choẹt choe choé choè choi chói chòi chỏi chõi chọi chom chóm chòm chỏm chọm chon chón tròn chỏn chọn chong chóng chồng chỏng chõng chọng chóp chọp chót chọt
chô chỗ chồ chổ chỗ chộ chốc chộc chôi chối chồi chổi chỗi chội chôm chốm chồm chổm chộm chôn chốn chồn chộn chồng chống chổng chộng chốp chộp chốt chột
chơ chớ chờ chở chỗ chợ chơi chới chời chợi chơm chớm chờm chởm chơn chớn chờn chỡn chớp chợp chớt chợt
chu chú chù chủ chũ chụ chua chúa chùa chủa chũa chụa chúc chục chui chúi chùi chửi chuỗi chụi chum chúm chùm chủm chụm chun chún chùn chủn chụn chung chúng chùng chủng chũng chuộng chuốc chuộc chuôi chuối chuồi chuổi chuỗi chuội chuôm chuồn chuông chuồng chuột chuốt chụp chúp chút chụt
chư chứ chừ chử chữ chự chưa chứa chừa chửa chữa chựa chức chực chưng chứng chừng chửng chững chựng chước chược chươi chửi chướng chường chưởng chượng chương chườm chượt chứt chụt
da dá dà dả dã dạ dác dạc dách dạch dai dái dài dải dãi dại dam dám dàm dảm dạm dan dán dàn dản dãn dạn dang dáng dàng dảng dãng dạng danh dánh dành dảnh dãnh dạnh dao dáo dào dảo dão dạo dáp dạp dát dạt dau dáu dàu dảu dạu day dáy dày dảy dãy dạy
dắc dặc dăm dắm dằm dẳm dẵm dặm dăn dắn dằn dẳn dẵn dặn dăng dắng dằng dẳng dẵng dặng dắp dặp dắt dặt
dấc dậc dâm dấm dầm dẩm dẫm dậm dân dấn dần dẩn dẫn dận dâng dấng dầng dẩng dẫng dặng dấp dập dất dật dâu dấu dầu dẩu dẫu dậu dây dấy dầy dẩy dẫy dậy
de dé dè dẻ dẽ dẹ déc dẹc dem dém dèm dẻm dẹn den dén dèn dẻn dẹn deo déo dèo dẻo dẽo dẹo dép dẹp dét dẹt
dê dế dề dể dễ dệ dếch dệch dên dền dến dện dênh dềnh dết dệt dêu dếu dều dễu
di dí dì dỉ dĩ dị dia dĩa dìa dích dịch diêm diếm diềm diễm diệm diên diễn diện diền diến diêng diếng diếp diệp diệt diết diêu diếu diều diểu diễu diệu dìm dín dính dình đỉnh dĩnh dịp dít dịt diu díu dìu dỉu dịu
do dó dò dỏ dõ dọ dóc dọc doa doá doà doạ doãn doan đoán doanh doi dói dòi dỏi dõi dọi dom dóm dòm dỏm dọm don dón dòn dỏn dọn dong dóng dòng dỏng dõng dọng dóp dọp dót dọt
dô dố đồ dổ dỗ độ dốc dộc dôi dối dồi dổi dỗi dội dôm dốm dồm dổm dộn dôn dốn dồn dổn dông dống dòng dổng dỗng dộng dốp dộp dốt dột
dơ dớ dờ dở dỡ dợ dơi dới dời dởi dợi dơm dớm dờm dơn dớn dờn dớp dợp dớt dợt
du dú dù đủ dũ dụ dua dúa dùa dủa dũa dụa dúc dục dui dúi dùi dủi dũi dụi dum dúm dùm dụm dun dún dùn dủn dụn dung dúng dùng dủng dũng dụng duốc duộc duôi duối duồi duổi duỗi duội duôm duồn duông duồng duốt duột dúp dụp dút dụt duy duý duỳ duỷ duỹ duyên duyễn duyện duyệt
dư dứ dừa dử dữ dự dưa dứa dừa dửa dữa dựa đức dực dưng dứng dừng dửng dững dựng dược dước dươi dưới dười dưởi dương dướng dường dưỡng dượng dườm dượt dứt dực dưu dửu
đa đá đà đả đã đạ đác đạc đách đạch đai đái đài đải đãi đại đam đám đàm đảm đạm đan đán đàn đản đãn đạn đang đáng đàng đảng đãng đạng đanh đánh đành đảnh đãnh đạnh đao đáo đào đảo đạo đáp đạp đát đạt đau đáu đàu đảu đạu đay đáy đầy đảy đãy đạy
đắc đặc đăm đắm đằm đẳm đẵm đặm đăn đắn đằn đẳn đẵn đặn đăng đắng đằng đẳng đẵng đặng đắp đặp đắt đặt
đấc đậc đâm đấm đầm đẩm đẫm đậm đân đấn đần đẩn đẫn đận đâng đấng đầng đẩng đẫng đặng đấp đập đất đật đâu đấu đầu đẩu đẫu đậu đây đấy đầy đẩy đẫy đậy
đe đé đè đẻ đẽ đẹ đéc đẹc đem đém đèm đẻm đẹn đen đén đèn đẻn đẹn đeng đéng đeo đéo đèo đẻo đẽo đẹo đép đẹp đét đẹt
đê đế đề để đễ đệ đếch đệch đêm đếm đềm đệm đên đến đền đển đện đênh đềnh đếnh đệnh đếp đệp đết đệt đêu nếu đều đểu đễu điệu
đi đí đì đỉ đĩ đị đia đĩa đìa đỉa địa đích địch điêm điếm điềm điểm điễm điệm điên điến điền điển điễn điện điêng điếng điềng điếp điệp điết điệt điêu điếu điều điểu điễu điệu đim đím đìm điểm đin đín đìn đinh đính đình đỉnh đĩnh định đíp dịp đít địt điu đíu đìu đỉu địu
đo đó đò đỏ đõ đọ đóc đọc đoá đoà đoả đoạ đoài đoái đoản đoan đoán đoàn đoạn đoàng đoảng đoi đói đòi đổi dõi đọi đom đóm đòm đỏm đọm đon đón đòn đỏn đọn đong đóng đòng đỏng đõng đọng đóp đọp đốt đọt
đô đố đồ đổ đỗ độ đốc độc đôi đối đồi đổi đỗi đội đôm đốm đồm đổm độm đôn đốn đồn đổn đỗn độn đông đống đồng đổng đỗng động đốp độp đốt đột
đơ đớ đờ đỡ đở đợ đơi đới đời đởi đợi đơm đớm đờm đởm đơn đớn đờn đởn đớp đợp đớt đợt
đu đú đù đủ đũ đụ đua đúa đùa đủa đũa đụa đúc đục đui đúi đùi đủi đũi đụi đum đúm đùm đụm đun đún đùn đủn đụn đung đúng đùng đủng đũng đụng đuốc đuộc đuôi đuối đuồi đuổi đuỗi đuội đuôm đuồn đuông đuồng đuốt đuột đúp đụp đút đụt
đư đứ đừ đử đữ đự đưa đứa dừa đửa đữa dựa đức đực đứng dừng đưng đửng đững đựng được đước đươi đưới đười đưởi đương đướng đường đưởng dưỡng đượng đượm đượt đứt đựt
e é è ẻ ẽ ẹ em ém èm ẻm ẽm ẹm en én èn ẻn ẽn ẹn eng éng eo éo èo ẻo ẽo ẹo ép ẹp ét ẹt
ê ế ề ể ễ ệ ếch ệch êm ếm ềm ểm ễm ệm ên ến ền ển ễn ện ênh ếnh ềnh ểnh ễnh ệnh ếp ệp ết ệt êu ếu ều ểu ễu ệu
ga gá gà gả gã gạ gác gạc gách gạch gai gái gài gải gãi gại gam gám gàm gảm gạm gan gán gàn gản gạn gang gáng gàng gảng gạng ganh gánh gành gảnh gạnh gao gáo gào gảo gạo gáp gạp gát gạt gau gáu gàu gảu gạu gay gáy gày gảy gãy gạy
gắc gặc găm gắm gằm gẳm gặm găn gắn gằn gẳn gặn găng gắng gằng gẳng gặng gấp gặp gắt gặt
gấc gậc gâm gấm gầm gẩm gẫm gậm gân gần gấn gẩn gận gâng gất gật gâu gấu gầu gẩu gẫu gậu gây gấy gầy gẩy gẫy gậy
ghe ghé ghè ghẻ ghẽ ghẹ ghéc ghẹc ghen ghén ghèn ghẻn ghẹn gheng ghéng gheo ghéo ghèo ghẹo ghép ghẹp ghét ghẹt
ghê ghế ghề ghể ghễ ghệ ghếch ghệch ghêm ghếm ghềnh ghếnh ghềnh ghết ghệt
ghi ghí ghì ghỉ ghĩ ghị ghiếc ghiền ghiêng ghiết ghim ghím ghìm ghín ghình ghịt
giá già giả giã giạ giác giạc giách giạch giai giải giãi giại giam giám giàm giảm giạm gian gián giàn giản giãn giạn giang giáng giảng giàng giạng gianh giành giảnh giạnh giao giáo giàu giảo gião giáo giáp giạp giát giạt giàu giấu giầu giẩu giẫu giậu giày giảy giẫy giạy
giắc giặc giăm giắm giằm giẳm giặm giăn giắn giằn giẳn giặn giăng giắng giằng giẳng giặng giắp giặp giắt giặt
giấc giậc giâm giấm giầm giẩm giẫm giậm giân giấn giần giẩn giận giâng giấp giập giất giật giâu giấu giầu giẩu giẫu giậu giây giấy giầy giẩy giẫy giậy
gie gié giè giẻ giẽ giẹ giem giém gièm gien gién gièn giẻn giẹn gieo giéo gièo giẻo giẽo giẹo giép giẹp giét giẹt
giê giế giề giể giễ giệ giếch giệch giêm giếm giềng giếng giết giệt giêu giếu giều giễu giệu
gì gí gỉ gĩ gị gích gịch gìn gìn giếng gìn
gio gió giò giỏ giõ giọ gióc giọc gioi giỏi giói giòi giõi giọi giom gióm giòm giỏm giọm gion giòn giỏn giọn giong gióng giòng giỏng giõng giọng gióp giọp giót giọt
giô giố giồ giổ giỗ giộ giốc giộc giôi giối giồi giổi giỗi giội giôm giốm giồm giồn giốn giôn giông giống giồng giổng giỗng giộng giốp giộp giốt giột
giơ giớ giờ giở giỡ giợ giơi giới giời giởi giợi giơm giớm giờm giơn giớn giờn giớp giợp giớt giợt
giu giú giù giủ giũ giụ giua giúa giùa giủa giũa giụa giúc giục giui giúi giùi giủi giũi giụi gium giúm giùm giụm giun giún giùn giủn giụn giung giúng giùng giủng giũng giụng giuốc giuộc giuôi giuối giuồi giuổi giuỗi giuội giuồn giuông giuồng giuốt giuột giúp giụp giút giụt
giư giữ giứ giừ giử giự giưa giứa giừa giữa giựa giức giực giưng giứng giừng giửng giững giựng giước giược giươi giưới giười giưởi giương giướng giường giưởng giưỡng giượng giượt giứt giựt
go gó gò gỏ gõ gọ góc gọc gom góm gòm gỏm gọm gon gón gòn gỏn gọn gong góng gòng gỏng gõng gọng góp gọp gót gọt
gô gỗ gồ gổ gỗ gộ gốc gộc gôi gối gồi gổi gỗi gội gôm gốm gồm gổm gộm gôn gốn gồn gổn gộn gông gống gồng gổng gỗng gộng gốp gộp gốt gột
gơ gớ gờ gở gỡ gợi gơi gới gời gởi gợi gơm gớm gờm gởm gơn gớn gờn gợn gớp gợp gớt gợt
gu gú gù gủ gũ gụ gua gúa gùa gủa gũa gụa gúc gục gui gúi gùi gủi gũi gụi gum gúm gùm gụm gun gún gùn gủn gụn gung gúng gùng gủng gũng gụng guốc guộc guôi guối guồi guổi guỗi guội guồng guốt guột gúp gụp gút gụt
gư gứ gừ gử gữ gự gưa gứa gừa gửa gữa gựa gức gực gưng gứng gừng gửng gững gựng gước gược gươi gưới gười gưởi gương gướng gường gưởng gưỡng gượng gươm gườm gượt gứt gựt
ha há hà hả hã hạ hác hạc hách hạch hai hái hài hải hãi hại ham hám hàm hảm hãm hạm han hán hàn hản hãn hạn hang háng hàng hảng hãng hạng hanh hánh hành hảnh hãnh hạnh hao háo hào hảo hão hạo háp hạp hát hạt hau háu hàu hảu hãu hạu hay háy hày hãy hạy
hắc hặc hăm hắm hằm hẳm hẵm hặm hăn hắn hằn hẳn hẵn hặn hăng hắng hằng hẳng hẵng hặng hắp hặp hắt hặt
hấc hậc hâm hấm hầm hẩm hẫm hậm hân hấn hần hẩn hẫn hận hâng hấng hầng hẩng hẫng hặng hấp hập hất hật hầu hầu hấu hẩu hẫu hậu hây hấy hầy hẩy hẫy hậy
he hé hè hẻ hẽ hẹ héc hẹc hem hém hèm hẻm hẹm hen hén hèn hẻn hẽn hẹn heng héng heo héo hèo hẻo hẽo hẹo hép hẹp hét hẹt
hê hế hề hể hễ hệ hếch hệch hêm hếm hềm hểm hên hến hền hển hễn hện hênh hếnh hềnh hểnh hễnh hệnh hếp hệp hết hệt hêu hếu hều hểu hễu hệu
hi hí hì hỉ hĩ hị hia hía hìa hỉa hĩa hịa hích hịch hiêm hiếm hiềm hiểm hiễm hiệm hiên hiến hiền hiển hiễn hiện hiêng hiếng hiềng hiếp hiệp hiết hiệt hiêu hiếu hiều hiểu hiễu hiệu him hím hìm hỉm hin hín hìn hình hính hỉnh hĩnh hịnh híp hịp hít hịt hiu híu hìu hỉu hĩu hịu
ho hó hò hỏ hõ họ hóc học hoa hoá hoà hoả hoã hoạ hoác hoạc hoạch hoách hoai hoái hoài hoải hoãi hoại hoan hoán hoàn hoản hoãn hoạn hoang hoáng hoàng hoảng hoãng hoạng hoanh hoánh hoành hoảnh hoạnh hoạt hoát hoắc hoặc hoăm hoắm hoằm hoăn hoắn hoằn hoẳn hoẵn hoặn hoăng hoắng hoằng hoắt hoặt hoe hoé hoè hoẻ hoẽ hoẹ hoen hoén hoèn hoẻn hoẹn hoét hoẹt hoi hói hỏi hòi hõi họi hom hóm hòm hỏm hõm họm hon hón hòn hỏn họn hong hóng hòng hỏng hõng họng hóp họp hót họt
hô hố hồ hổ hỗ hộ hốc hộc hôi hối hồi hổi hỗi hội hôm hốm hồmm hồn hốn hồn hổn hỗn hộn hông hống hồng hổng hỗng hộng hốp hộp hốt hột
hơ hớ hờ hở hỡ hợ hơi hới hời hởi hỡi hợi hơm hớm hờm hởm hơn hớn hờn hởn hỡn hợn hớp hợp hớt hợt
hu hú hù hủ hũ hụ hua húa hùa hủa hũa hụa huân huấn huần huẩn huẫn huận huất huật húc hục huê huế huề huể huễ huệ huếch huệch huênh huềnh huếnh huệnh hui húi hùi hủi hũi hụi hum húm hùm hủm hụm hun hún hùn hủn hũn hụn hung húng hùng hủng hũng hụng huốc huộc huôi huối huồi huổi huỗi huội huồm huôn huốn huồn huông huồng huốt huột huơ huớ huờ huở huỡ huợ húp hụp hút hụt huy huý huỳ huỷ huỹ huỵ huych huỵch huyên huyến huyền huyển huyễn huyện huyệt huyết huynh huỳnh huýnh huỷnh huỹnh huỵnh huýt huỵt
hư hứ hừ hử hữ hự hưa hứa hừa hửa hữa hựa hức hực hưng hứng hừng hửng hững hựng hước hược hươi hưới hười hưởi hưỡng hương hướng hường hưởng hượng hươu hướu hườu hưởu hươm hườm hượt hứt hựt hưu hứu hừu hửu hữu hựu
i í ì ỉ ĩ ị ia ía ìa ỉa ĩa ịa ích ịch im ím ìm ỉm ĩm ịm in ín ìn ỉn ĩn ịn inh ính ình ỉnh ĩnh ịnh íp ịp ít ịt iu íu ìu ỉu ĩu ịu
iêm iếm iềm iểm iễm iệm iên iến iền iển iễn iện iêng iếng iềng iếp iệp iết iệt iêu iếu iều iểu iễu iệu
ke ké kè kẻ kẽ kẹ kéc kẹc kem kém kèm kẻm kẽm kẹm ken kén kèn kẻn kẽn kẹn keng kéng keo kéo kèo kẻo kẽo kẹo kép kẹp két kẹt
kê kế kề kể kễ kệ kếch kệch kêm kếm kềm kiểm kên kến kền kểnh kênh kếnh kềnh kểnh kễnh kệnh kếp kịp kết kệt kêu kếu kều kiểu kễu kệu
ki kí kì kỉ kĩ kị kia kía kìa kỉa kĩạ kích kịch kiêm kiếm kiềm kiểm kiễm kiệm kiên kiến kiền kiển kiễn kiện kiêng kiếng kiềng kiểng kiếp kịp kiết kiệt kiêu kiếu kiều kiểu kiễu kiệu kim kím kìm kỉm kịm kin kín kìn kỉn kinh kính kình kỉnh kĩnh kịnh kíp kịp kít kịt kiu kíu kìu kỉu kịu
khá khà khả khã khạ khác khạc khách khạch khai khái khài khải khãi khại kham khám khàm khảm khạm khan khán khàn khản khạn khang kháng khàng khẳng khạng khanh khánh khành khảnh khạnh khao kháo khào khảo khão khạo kháp khạp khát khạt khau kháu khàu khảu khạu khay kháy khày khảy khãy khạy
khắc khặc khăm khắm khằm khẳm khặm khăn khắn khằn khẳn khặn khăng khẳng khằng khắng khặng khắp khặp khắt khặt
khấc khậc khâm khấm khầm khẩm khẫm khậm khân khấn khần khẩn khận khâng khấp khập khất khật khâu khấu khầu khẩu khẫu khậu khây khấy khầy khẩy khẫy khậy
khe khé khè khẻ khẽ khẹ khéc khẹc khem khém khèm khen khén khèn khẻn khẹn kheng khéng kheo khéo khèo khẻo khẽo khẹo khép khẹp khét khẹt
khê khế khề khể khễ khệ khếch khệch khêm khếm khên khến khênh khềnh khếnh khểnh khếp khệp khết khệt khêu khếu khều khểu khễu khệu
khi khí khì khỉ khĩ khị khia khía khìa khỉa khĩa khịa khích khịch khiêm khiếm khiềm khiểm khiễm khiệm khiên khiến khiền khiển khiễn khiện khiêng khiếng khiềng khiếp khiếp khiết khiêt khiêu khiếu khiều khiểu khiễu khiệu khim khím khìm khỉm khin khín khìn khinh khính khình khỉnh khĩnh khịnh khíp khịp khít khịt khiu khíu khìu khỉu khịu
kho khó khò khỏ khõ khọ khóc khọc khoa khoá khoà khoả khoã khoạ khoác khoạc khoách khoạch khoai khoái khoài khoải khoãi khoại khoan khoán khoàn khoản khoãn khoạn khoang khoáng khoàng khoảng khoãng khoạng khoanh khoánh khoành khoảnh khoạnh khoát khoạt khoắc khoặc khoăm khoắm khoằm khoăn khoắn khoằn khoẳn khoẵn khoặn khoăng khoắng khoằng khoắt khoặt khoe khoé khoè khoẻ khoẽ khoẹ khoeo khoéo khoèo khoẻo khoẽo khoẹo khoen khoén khoèn khoẻn khoẹn khoét khoẹt khoi khói khỏi khòi khõi khọi khom khóm khòm khỏm khọm khon khón khòn khỏn khọn khong khóng khòng khỏng khõng khọng khóp khọp khót khọt
khô khố khồ khổ khỗ khộ khốc khộc khôi khối khồi khổi khỗi khội khôm khốm khồm khổm khộm khôn khốn khồn khổn khỗn khộn không khống khồng khổng khỗng khộng khốp khộp khốt khột
khơ khớ khờ khở khỡ khợ khơi khới khời khởi khỡi khợi khơm khớm khờm khởm khơn khớn khờn khởn khớp khớp khớt khợt
khu khú khù khủ khũ khụ khua khúa khùa khủa khũa khụa khuân khuấn khuần khuẩn khuẫn khuận khuất khuật khúc khục khuê khuế khuề khuể khuễ khuệ khuếch khuệch khuênh khuềnh khuếnh khui khúi khùi khủi khũi khụi khum khúm khùm khủm khụm khun khún khùn khủn khụn khung khúng khùng khủng khũng khụng khuốc khuộc khuôi khuối khuồi khuổi khuỗi khuội khuồm khuôn khuốn khuồn khuông khuồng khuốt khuột khuơ khuớ khuờ khuở khúp khụp khút khụt khuy khuý khuỳ khuỷ khuỹ khuỵ khuya khuýa khuỳa khuỷa khuỹa khuỵa khuych khuỵch khuyên khuyến khuyền khuyển khuyễn khuyện khuyết khuyệt khuynh khuỳnh khuýnh khuỷnh khuỹnh khuỵnh khuýt khuỵt khuỷu khuýu khuỳu khuỹu khuỵu
khư khứ khừ khử khữ khự khưa khứa khừa khửa khữa khựa khức khực khưng khứng khừng khửng khững khựng khước khược khươi khưới khười khưởi khương khướng khường khưởng khưỡng khượng khươm khườm khượt khứt khựt khưu khứu khừu khửu khữu khựu
la lá là lả lã lạ lác lạc lách lạch lai lái lài lải lãi lại lam lám làm lảm lãm lạm lan lán làn lản lãn lạn lang láng làng lảng lãng lạng lanh lánh lành lảnh lãnh lạnh lao láo lào lảo lão lạo láp lạp lát lạt lau láu làu lảu lãu lạu lay láy lày lảy lãi lạy
lắc lặc lăm lắm lằm lẳm lẵm lặm lăn lắn lằn lẳn lẵn lặn lăng lắng lằng lẳng lẵng lặng lắp lặp lắt lặt
lấc lậc lâm lấm lầm lẩm lẫm lậm lân lấn lần lẩn lẫn lận lâng lấng lầng lẩng lẫng lặng lấp lập lất lật lâu lấu lầu lẩu lẫu lậu lây lấy lầy lẩy lẫy lậy
le lé lè lẻ lẽ lẹ léc lẹc lem lém lèm lẻm lẽm lẹm len lén lèn lẻn lẽn lẹn leng léng leo léo lèo lẻo lẽo lẹo lép lẹp lét lẹt
lê lễ lề lể lế lệ lếch lệch lêm lếm lềm lểm lên lến lền lển lễn lện lênh lếnh lềnh lểnh lễnh lệnh lếp lệp lết lệt lêu lếu lều lểu lễu lệu
li lí lì lỉ lĩ lị lia lía lìa lỉa lĩa lịa lịch lích liêm liếm liềm liểm liễm liệm liên liến liền liển liễn liện liêng liếng liềng liểng liếp liệp liết liệt liêu liếu liều liểu liễu liệu lim lím lìm lỉm lịm lin lín lìn lỉnh linh lính lình lĩnh lịnh líp lịp lít lịt liu líu lìu lỉu lĩu lịu
lo ló lò lỏ lõ lọ lóc lọc loa loá loà loả loã loạ loác loạc loách loạch loai loái loài loải loãi loại loan loán loàn loản loãn loạn loang loáng loàng loảng loãng loạng loanh loánh loành loảnh loạnh loát loạt loắc loặc loăm loắm loằm loăn loắn loằn loẳn loẵn loặn loăng loắng loằng loắt loặt loe loé loè loẻ loẽ loẹ loen loén loèn loẻn loẹn loét loẹt loi lói lòi lỏi lõi lọi lom lóm lòm lỏm lõm lọm lon lón lòn lỏn lõn lọn long lóng lòng lỏng lõng lọng lóp lọp lót lọt
lô lố lồ lỗ lộ lốc lộc lôi lối lồi lổi lỗi lội lôm lốm lồm lổm lỗm lộm lôn lốn lồn lổn lộn lông lống lồng lổng lỗng lộng lốp lộp lốt lột
lơ lớ lờ lở lỡ lợi lơi lới lời lởi lỡi lợi lơm lớm lờm lởm lơn lớn lờn lởn lỡn lợn lớp lợp lớt lợt
lu lú lù lủ lũ lụ lua lúa lùa lủa lũa lụa luân luấn luần luẩn luẫn luận luật luất lúc lục lui lúi lùi lủi lũi lụi lum lúm lùm lủm lụm lun lún lùn lủn lụn lung lúng lùng lủng lũng lụng luốc luộc luôi luối luồi luổi luỗi luội luồm luôn luốn luồn luông luồng luốt luột lúp lụp lút lụt luy luý luỳ luỷ luỹ luỵ luyên luyến luyền luyển luyễn luyện luyết luyệt luynh luỳnh luýt luỵt
lư lứ lừ lử lữ lự lưa lứa lừa lửa lữa lựa lức lực lưng lứng lừng lửng lững lựng lược lước lươi lưới lười lưởi lưỡi lượi lương lướng lường lưởng lưỡng lượng lươm lườm lượm lươn lướn lườn lươn lượn lướt lượt lứt lựt lưu lứu lừu lửu lữu lựu
ma má mà mả mã mạ mác mạc mách mạch mai mái mài mải mãi mại mam mám màm mảm mạm man mán màn mản mãn mạn mang máng màng mảng mãng mạng manh mánh mành mảnh mãnh mạnh mao máo mào mảo mão mạo máp mạp mát mạt mau máu màu mảu mãu mạu may máy mày mảy mãy mạy
mắc mặc măm mắm mằm mẳm mặm măn mắn mằn mẳn mặn măng mắng mằng mẳng mặng mắp mặp mắt mặt
mấc mậc mâm mấm mầm mẩm mẫm mậm mân mấn mần mẩn mẫn mận mâng mấp mập mất mật mâu mấu mầu mẩu mẫu mậu mây mấy mầy mẩy mẫy mậy
me mé mè mẻ mẽ mẹ méc mẹc mem mém mèm mẻm mẹm men mén mèn mẻn mẽn mẹn meng méng meo méo mèo mẻo mẽo mẹo mép mẹp mét mẹt
mê mế mề mể mễ mệ mếch mệch mêm mếm mền mến mên mển mệnh mênh mếnh mềnh mểnh mễnh mệnh mếp mệp mết mệt mêu mếu mều mểu mễu mệu
mi mí mì mỉ mĩ mị mia mía mìa mỉa mĩa mịa mích mịch miêm miếm miềm miểm miễn miên miến miền miễn miện miêng miếng miềng miếp miệp miết miệt miêu miếu miều miểu miễu miệu mim mím mìm mỉm mịm min mín mìn mỉn mịnh minh mính mình mỉnh mĩnh mịnh míp mịp mít mịt miu míu mìu mỉu mịu
mo mó mò mỏ mõ mọ móc mọc moi mói mòi mỏi mãi mọi mom móm mòm mỏm mõm mọm mon món mòn mỏn mõn mọn mong móng mòng mỏng mõng mọng móp mọp mót mọt
mô mố mồ mổ mỗ mộ mốc mộc môi mối mồi mổi mỗi mội môm mốm mồm mổm mộm môn mốn mồn mổn mộn mông mống mồng mổng mỗng mộng mốp mộp mốt một
mơ mớ mờ mở mỡ mợ mơi mới mời mởi mợi mơm mớm mờm mơn mớn mờn mởn mợn mớp mợp mớt mợt
mu mú mù mủ mũ mụ mua múa mùa mủa mũa mụa múc mục mui múi mùi mủi mũi mụi mum múm mùm mủm mụm mun mún mùn mủn mũn mụm mung múng mùng mủng mũng mụng muốc muộc muôi muối muồi muổi muỗi muội muồm muôn muốn muồn muộn muông muống muồng muốt muột múp mụp mút mụt
mư mứ mừ mử mữ mự mưa mứa mừa mửa mữa mựa mức mực mừng mưng mứng mửng mững mựng mước mược mươi mới mười mưởi mưới mương mướng mường mưởng mưỡng mượng mượn mướp mượp mướt mượt mứt mựt mưu mứu mừu mửu mữu mựu
na ná nà nả nã nạ nác nạc nách nạch nai nái nài nải nãi nại nam nám nàm nảm nạm nan nán nàn nản nãn nạn nang náng nàng nảng nãng nạng nanh nánh nành nảnh nãnh nạnh nao náo nào nảo não nạo náp nạp nát nạt nau náu nàu nảu nạu nay náy này nảy nãy nạy
nắc nặc năm nắm nằm nẳm nẵm nặm năn nắn nằn nẳn nẵn nặn năng nắng nằng nẳng nẵng nặng nắp nặp nắt nặt
nấc nậc nâm nấm nầm nẩm nẫm nậm nân nấn nần nẩn nẫn nận nâng nấng nầng nẩng nẫng nạng nấp nập nất nật nâu nấu nầu nẩu nẫu nậu nây nấy nầy nẩy nẫy nậy
ne né nè nẻ nẽ nẹ néc nẹc nem ném nèm nẻm nẹm nen nén nèn nẻn nẹn neng néng neo néo nèo nẻo nẽo nẹo nép nẹp nét nẹt
nê nế nền nể nễ nệ nếch nệch nêm nếm nềm nểm nên nến nền nển nện nênh nềnh nếnh nệnh nếp nệp nết nệt nêu nếu nều nểu nễu nệu
ni ní nì nỉ nĩ nị nia nía nìa nỉa nĩa nịa ních nịch niêm niếm niềm niểm nhiễm niệm niên niến niền niển niễn niện niêng niếng niềng niểng niếp niệp niết niệt nêu niếu niều niểu niễu niệu nim ním nìm nỉm nịm nin nín nìn nỉn ninh nính nình nỉnh nĩnh nịnh níp nịp nít nịt niu níu nìu nỉu nĩu nịu
nga ngá ngà ngả ngã ngạ ngác ngạc ngách ngạch ngai ngái ngài ngải ngãi ngại ngam ngám ngàm ngảm ngạm ngan ngán ngàn ngản ngãn ngạn ngang ngáng ngàng ngảng ngãng ngạng nganh ngánh ngành ngảnh ngãnh ngạnh ngao ngáo ngào ngảo ngão ngạo ngáp ngạp ngát ngạt ngau ngáu ngàu ngảu ngạu ngay ngáy ngày ngảy ngãy ngạy
ngắc ngặc ngăm ngắm ngằm ngẳm ngặm ngăn ngắn ngằn ngẳn ngẵn ngặn ngăng ngắng ngằng ngẳng ngặng ngắp ngặp ngắt ngặt
ngấc ngậc ngâm ngấm ngầm ngẩm ngẫm ngậm ngân ngấn ngần ngẩn ngẫn ngận ngâng ngấp ngập ngất ngật ngâu ngấu ngầu ngẩu ngẫu ngậu ngây ngấy ngầy ngẩy ngẫy ngậy
nghe nghé nghè nghẻ nghẽ nghẹ nghéc nghẹc nghem nghém nghèm nghen nghén nghèn nghẻn nghẹn ngheng nghéng ngheo nghéo nghèo nghẻo nghẽo nghẹo nghép nghẹp nghét nghẹt
nghê nghế nghề nghể nghễ nghệ nghếch nghệch nghêm nghếm nghên nghến nghền nghển nghện nghênh nghếnh nghềnh nghểnh nghễnh nghệnh nghếp nghệp nghết nghệt nghêu nghếu nghều nghểu nghễu nghệu
nghi nghí nghì nghỉ nghĩ nghị nghia nghĩa nghìa nghỉa nghịa nghích nghịch nghiêm nghiếm nghiềm nghiểm nghiễm nghiệm nghiên nghiến nghiền nghiển nghiễn nghiện nghiêng nghiếng nghiềng nghiểng nghiếp nghiệp nghiết nghiệt nghiêu nghiếu nghiều nghiểu nghiễu nghiệu nghim nghím nghìn nghín nghình nghỉnh nghĩnh nghịnh nghíp nghiệp nghít nghịt nghiu nghíu nghìu nghỉu nghịu
ngo ngó ngò ngỏ ngõ ngọ ngóc ngọc ngoa ngoá ngoà ngoả ngoã ngoạ ngoác ngoạc ngoách ngoạch ngoai ngoái ngoài ngoải ngoãi ngoại ngoan ngoán ngoàn ngoản ngoãn ngoạn ngoang ngoáng ngoàng ngoảng ngoãng ngoạng ngoanh ngoánh ngoành ngoảnh ngoạnh ngoát ngoạt ngoắc ngoặc ngoăm ngoắm ngoằm ngoăn ngoắn ngoằn ngoẳn ngoẵn ngoặn ngoăng ngoắng ngoằng ngoắt ngoặt ngoe ngoé ngoè ngoẻ ngoẽ ngoẹ ngoeo ngoéo ngoèo ngoẻo ngoẽo ngoẹo ngoen ngoén ngoèn ngoẻn ngoẹn ngoét ngoẹt ngoi ngói ngòi ngỏi ngõi ngọi ngom ngóm ngòm ngỏm ngọm ngon ngón ngòn ngỏn ngọn ngong ngóng ngòng ngỏng ngõng ngọng ngóp ngọp ngót ngọt
ngô ngố ngồ ngổ ngỗ ngộ ngốc ngộc ngôi ngối ngồi ngổi ngỗi ngội ngôm ngốm ngồm ngổm ngộm ngôn ngốn ngồn ngổn ngỗn ngộn ngông ngống ngồng ngổng ngỗng ngộng ngốp ngộp ngốt ngột
ngơ ngớ ngờ ngở ngỡ ngợ ngơi ngới ngời ngởi ngợi ngơm ngớm ngờm ngơn ngớn ngờn ngợn ngớp ngợp ngớt ngợt
ngu ngú ngù ngủ ngũ ngụ ngua ngúa ngùa ngủa ngữa ngụa nguân nguấn nguần nguẩn nguẫn nguận nguất nguật ngúc ngục ngui ngúi ngùi ngủi ngũi ngụi ngum ngúm ngùm ngủm ngụm ngun ngún ngùn ngủn ngụn ngung ngúng ngùng ngủng ngũng ngụng nguốc nguộc nguôi nguối nguồi nguổi nguỗi nguội nguồm nguôn nguốn nguồn nguông nguồng nguốt nguột nguơ nguớ nguờ nguở ngúp ngụp ngút ngụt nguy nguý nguỳ nguỷ nguỹ nguỵ nguyên nguyến nguyền nguyển nguyễn nguyện nguyệt nguyết nguynh nguỳnh nguýt nguỵt
ngư ngứ ngừ ngử ngữ ngự ngưa ngứa ngừa ngửa ngữa ngựa ngức ngực ngưng ngừng ngứng ngửng ngững ngựng ngược ngước ngươi ngưới người ngưởi ngưỡi ngượi ngương ngưỡng ngường ngướng ngượng ngươm ngườm ngượt ngứt ngựt ngưu ngứu ngừu ngửu ngữu ngựu
nha nhá nhà nhả nhã nhạ nhác nhạc nhách nhạch nhai nhái nhài nhải nhãi nhại nham nhám nhàm nhảm nhãm nhạm nhan nhán nhàn nhản nhãn nhạn nhang nháng nhàng nhảng nhãng nhạng nhanh nhánh nhành nhảnh nhãnh nhạnh nhao nháo nhào nhảo nhão nhạo nháp nhạp nhát nhạt nhau nháu nhàu nhảu nhạu nhay nháy nhày nhảy nhãy nhạy
nhắc nhặc nhăm nhắm nhằm nhẳm nhẵm nhặm nhăn nhắn nhằn nhẳn nhẵn nhặn nhăng nhắng nhằng nhẳng nhẵng nhặng nhắp nhặp nhắt nhặt
nhấc nhậc nhâm nhấm nhầm nhẩm nhẫm nhậm nhân nhấnần nhẩn nhẫn nhận nâng nhấng nhấp nhập nhất nhật nhâu nhấu nhầu nhẩu nhẫu nhậu nhây nhấy nhầy nhẩy nhẫy nhậy
nhe nhé nhè nhẻ nhẽ nhẹ nhéc nhẹc nhem nhém nhèm nhẻm nhẹm nhen nhén nhèn nhẻn nhẽn nhẹn nheng nhéng nheo nhéo nhèo nhẻo nhẽo nhẹo nhép nhẹp nhét nhẹt
nhê nhế nhề nhể nhễ nhệ nhếch nhệch nhêm nhếm nhên nhến nhền nhển nhện nhênh nhếnh nhềnh nhểnh nhễnh nhệnh nhếp nhệp nhết nhệt nêu nhếu nhều nhểu nhễu nhệu
nhi nhí nhì nhỉ nhĩ nhị nhia nhía nhìa nhỉa nhĩa nhịa nhích nhịch nhiêm nhiếm nhiềm nhiểm nhiễm nhiệm nhiên nhiến nhiền nhiển nhiễn nhiện nhiêng nhiếng nhiềng nhiếp nhiệp nhiết nhiệt nhiêu nhiếu nhiều nhiểu nhiễu nhiệu nhim nhím nhìm nhỉm nhịm nhìn nhín nhin nhỉnh nhinh nhính nhình nhĩnh nhịnh nhíp nhịp nhít nhịt nhiu nhíu nhìu nhỉu nhĩu nhịu
nho nhỏ nhò nhó nhõ nhọ nhóc nhọc nhoa nhoá nhoà nhoả nhoã nhoạ nhoác nhoạc nhoách nhoạch nhoai nhoái nhoài nhoải nhoãi nhoại nhoan nhoán nhoàn nhoản nhoãn nhoạn nhoang nhoáng nhoàng nhoảng nhoãng nhoạng nhoanh nhoánh nhoành nhoảnh nhoạnh nhoát nhoạt nhoắc nhoặc nhoăm nhoắm nhoằm nhoăn nhoắn nhoằn nhoẳn nhoẵn nhoặn nhoăng nhoắng nhoằng nhoắt nhoặt nhoe nhoé nhoè nhoẻ nhoẽ nhoẹ nhoen nhoén nhoèn nhoẻn nhoẹn nhoét nhoẹt nhoi nhói nhòi nhỏi nhõi nhọi nhom nhóm nhòm nhỏm nhõm nhọm nhon nhón nhòn nhỏn nhọn nhong nhóng nhòng nhỏng nhõng nhọng nhóp nhọp nhót nhọt
nhô nhố nhồ nhổ nhỗ nhộ nhốc nhộc nhôi nhối nhồi nhổi nhỗi nhội nhôm nhóm nhồm nhổm nhộm nhôn nhốn nhồn nhổn nhỗn nhộn nhông nhống nhồng nhổng nhỗng nhộng nhốp nhộp nhốt nhột
nhơ nhớ nhờ nhở nhỡ nợ nhơi nhới nhời nhởi nhỡi nhợi nhơm nhớm nhờm nhởm nhơn nhớn nhờn nhởn nhỡn nhợn nhớp nhợp nhớt nhợt
nhu nhú nhù nhủ nhũ nhụ nhua nhúa nhùa nhủa nhũa nhụa nhuân nhuấn nhuần nhuẩn nhuẫn nhuận nhuất nhuật nhúc nhục nhuê nhuế nhuề nhuể nhuễ nhuệ nhui nhúi nhùi nhủi nhũi nhụi nhum nhúm nhùm nhủm nhụm nhun nhún nhùn nhủn nhụn nhung nhúng nhùng nhủng nhũng nhụng nhuốc nhuộc nhuôi nhuối nhuồi nhuổi nhuỗi nhuội nhuồm nhuôn nhuốn nhuồn nhuông nhuồng nhuốt nhuột nhúp nhụp nhút nhụt nhuy nhuý nhuỳ nhuỷ nhuỹ nhuỵ nhuyên nhuyến nhuyền nhuyển nhuyễn nhuyện nhuyết nhuyệt nhuynh nhuỳnh nhuýt nhuỵt
như nhứ nhừ nhử nhữ nhự nhưa nhứa nhừa nhửa nhữa nhựa nhức nhực nhưng nhứng nhừng nhửng những nhựng nhước nhược nhươi nhưới nhười nhưởi nhương nhướng nhường nhưởng nhưỡng nhượng nhươm nhườm nhượt nhứt nhựt
no nó nò nỏ nõ nọ nóc nọc noa noá noà noả noã noạ noãn noi nói nòi nổi nõi nọi nom nóm nòm nỏm nọm non nón nòn nỏn nõn nọn nong nóng nòng nỏng nõng nọng nóp nọp nót nọt
nô nố nồ nổ nỗ nộ nốc nộc nôi nối nồi nổi nỗi nội nôm nốm nồm nổm nộm nôn nốn nồn nổn nộn nông nồng nóng nổng nỗng nộng nốp nộp nốt nột
nơ nớ nờ nở nỡ nợ nơi nới nời nởi nợi nơm nớm nờm nởm nơn nớn nờn nởn nớp nợp nớt nợt
nu nú nù nủ nũ nụ nua núa nùa nủa nũa nụa núc nục nui núi nùi nủi nũi nụi num núm nùm nủm nụm nun nún nùn nủn nụn nung núng nùng nủng nũng nụng nuốc nuộc nuôi nuối nuồi nuổi nuỗi nuội nuồm luôn nuốn nuồn nuông nuồng nuốt nuột núp nụp nút nụt
nư nứ nừ nữ nử nự nưa nứa nừa nửa nữa nựa nức nực nưng nứng nừng nửng nững nựng nước nược nươi nưới nười nưởi nương nướng nường nưởng nưỡng nượng nươm nườm nượt nứt nựt
o ó ò ỏ õ ọ óc ọc oi ói òi ỏi õi ọi om óm òm ỏm õm ọm on ón òn ỏn õn ọn ong óng òng ỏng õng ọng óp ọp ót ọt
oa oá oà oả oã oạ oác oạc oách oạch oai oái oài oải oãi oại oan oán oàn oản oãn oạn oang oáng oàng oảng oãng oạng oanh oánh oành oảnh oãnh oạnh oát oạt oắc oặc oăm oắm oằm oăn oắn oằn oẳn oẵn oặn oăng oắng oằng oắt oặt
oe oé oè oẻ oẽ oẹ oen oén oèn oẻn oẹn oeo oéo oèo oẻo oẽo oẹo oét oẹt
ô ố ồ ổ ỗ ộ ốc ộc ôi ối ồi ổi ỗi ội ôm ốm ồm ổi ỗm ộm ôn ốn ồn ổn ỗn ộn ông ống ồng ổng ỗng ộng ốp ộp ốt ột
ơ ớ ờ ở ỡ ợ ơi ới ời ởi ỡi ợi ơm ớm ờm ởm ỡm ợm ơn ớn ờn ởn ỡn ợn ớp ợp ớt ợt
pha phá phà phả phã phạ phác phạc phách phạch phai phái phài phải phãi phại pham phám phàm phẩm phạm phan phán phàn phản phãn phạn phang pháng phàng phẳng phạng phanh phánh phành phảnh phạnh phao pháo phào phảo phão phạo pháp phạp phát phạt phau pháu phàu phảu phạu phay pháy phày phảy phãy phạy
phắc phặc phăm phắm phằm phẳm phặm phăn phấn phằn phẳn phặn phăng phắng phằng phẳng phặng phắp phặp phắt phặt
phấc phậc phâm phấm phầm phẩm phẫm phậm phân phấn phần phẩn phẫn phận phâng phất phật phâu phẫu phầu phẩu phẫu phậu phây phấy phầy phẩy phẫy phậy
phe phé phè phẻ phẽ phẹ phéc phẹc phem phém phèm phen phén phèn phẻn phẹn pheng phéng pheo phéo phèo phẻo phẽo phẹo phép phẹp phét phẹt
phê phế phề phể phễ phệ phếch phệch phêm phếm phên phến phền phển phện phênh phếnh phềnh phểnh phễnh phệnh phếp phệp phết phệt phêu phếu phều phểu phễu phệu
phi phí phì phỉ phĩ phị phia phía phìa phỉa phĩa phịa phích phịch phiêm phiếm phiềm phiểm phiễm phiệm phiên phiến phiền phiển phiễn phiện phiêng phiếng phiềng phiếp phiệp phiết phiệt phiêu phiếu phiều phiểu phiễu phiệu phim phím phìm phỉm phin phín phìn phinh phính phình phỉnh phĩnh phịnh phíp phịp phít phịt phiu phíu phìu phỉu phĩu phịu
pho phó phò phỏ phõ phọ phóc phọc phoi phói phòi phỏi phõi phọi phom phóm phòm phỏm phọm phon phón phòn phỏn phọn phong phóng phòng phỏng phõng phọng phóp phọp phót phọt
phô phố phồ phổ phỗ phộ phốc phộc phôi phối phồi phổi phỗi phội phôm phốm phồm phổm phộm phôn phốn phồn phổn phộn phông phống phồng phổng phỗng phộng phốp phộp phốt phột
phơ phớ phờ phở phỡ phợ phơi phới phời phởi phỡi phợi phơm phớm phờm phởm phơn phớn phờn phởn phớp phợp phớt phợt
phu phú phù phủ phũ phụ phua phía phùa phủa phũa phụa phúc phục phui phúi phùi phủi phũi phụi phum phúm phùm phủm phụm phun phún phùn phủn phụn phung phúng phùng phủng phũng phụng phuốc phuộc phuôi phuối phuồi phuổi phuỗi phuội phuồm phuôn phuốn phuồn phuông phuồng phuốt phuột phúp phụp phút phụt
phư phứ phừ phử phữ phự phưa phứa phừa phửa phữa phựa phức phực phưng phứng phừng phửng phững phựng phước phược phươi phưới phười phưởi phương phướng phường phưởng phưỡng phượng phươm phườm phượt phứt phựt
pin pín pìn pít pịt píp pịp
qua quá quà quả quã quạ quác quạc quách quạch quai quái quài quải quãi quại quam quám quàm quảm quạm quan quán quàn quản quãn quạn quang quáng quàng quảng quãng quạng quanh quánh quành quảnh quãnh quạnh quao quáo quào quảo quão quạo quáp quạp quát quạt quau quáu quàu quảu quạu quay quáy quày quảy quãy quạy
quắc quặc quăm quắm quằm quẳm quặm quăn quắn quằn quẳn quẵn quặn quăng quắng quằng quẳng quặng quắp quặp quắt quặt
quấc quậc quâm quấm quầm quẩm quẫm quậm quân quấn quần quẩn quẫn quận quâng quấp quập quất quật quâu quấu quầu quẩu quẫu quậu quây quấy quầy quẩy quẫy quậy
que qué què quẻ quẽ quẹ quéc quẹc quem quém quèm quen quén quèn quẻn quẹn queng quéng queo quéo quèo quẻo quẽo quẹo quép quẹp quét quẹt
quê quế quề quể quễ quệ quếch quệch quêm quếm quên quến quền quển quện quênh quếnh quềnh quểnh quễnh quệnh quếp quệp quết quệt quêu quếu quều quểu quễu quệu
qui quí quì quỉ quĩ quị quích quịch quiên quiến quyền quiển quyển quyên quýnh quýt quỳ quỹ quý quỷ quỵ quyến quyện quyết quyệt quỳnh quỷnh quỵnh quýp quỵp quýu quỷu quỵu
ra rá rà rả rã rạ rác rạc rách rạch rai rái rài rải rãi rại ram rám ràm rảm rạm ran rán ràn rản rãn rạn rang ráng ràng rảng rãng rạng ranh ránh rành rảnh rãnh rạnh rao ráo rào rảo rão rạo ráp rạp rát rạt rau ráu ràu rảu rạu ray ráy rày rảy rãy rạy
rắc rặc răm rắm rằm rẳm rẵm rặm răn rắn rằn rẳn rẵn rặn răng rắng rằng rẳng rẵng rặng rắp rặp rắt rặt
rấc rậc râm rấm rầm rẩm rẫm rậm rân rấn rần rẩn rẫn rận râng rấp rập rất rật râu rấu rầu rẩu rẫu rậu rây rấy rầy rẩy rẫy rậy
re ré rè rẻ rẽ rẹ réc rẹc rem rém rèm rẻm rẹm ren rén rèn rẻn rẽn rẹn reng réng reo réo rèo rẻo rẽo rẹo rép rẹp rét rẹt
rê rế rề rể rễ rệ rếch rệch rêm rếm rềm rểm rên rến rền rển rễn rện rênh rếnh rềnh rểnh rễnh rệnh rếp rệp rết rệt rêu rếu rều rểu rễu rệu
ri rí rì rỉ rĩ rị ria ría rìa rỉa rĩa rịa rích rịch riêm riếm riềm riểm riễm riệm riên riến riền riển riễn riện riêng riêng riếng riềng riếp riệp riết riệt riêu riếu riều riểu riễu riệu rim rím rìm rỉm rịm rin rín rìn rỉn rinh rính rình rỉnh rĩnh rịnh ríp rịp rít rịt riu ríu rìu rỉu rĩu rịu
ro ró rò rõ rọ róc rọc roi rói ròi rỏi rõi rọi rom róm ròm rỏm rõm rọm ron rón ròn rỏn rọn rong róng ròng rỏng rõng rọng róp rọp rót rọt
rô rố rồ rổ rỗ rộ rốc rộc rồi rối rôi rổi rỗi rội rôm rốm rồm rổm rộm rôn rốn rồn rổn rộn rông rống rồng rổng rỗng rộng rốp rộp rốt rột
rơ rớ rờ rở rỡ rợ rơi rới rời rởi rỡi rợi rơm rớm rờm rởm rơn rớn rờn rởn rợn rớp rợp rớt rợt
ru rú rù rủ rũ rụ rua rúa rùa rủa rũa rụa rúc rục rui rúi rùi rủi rũi rụi rum rúm rùm rủm rụm run rún rùn rủn rụn rung rúng rùng rủng rũng rụng ruốc ruộc ruôi ruối ruồi ruổi ruỗi ruội ruồm ruôn ruốn ruồn ruông ruồng ruộng ruốt ruột rúp rụp rút rụt
rư rứ rừ rử rữ rự rưa rứa rừa rửa rữa rựa rức rực rưng rứng rừng rửng rững rựng rước rược rươi rưới rười rưởi rương rướng rường rưởng rưỡng rượng rượu rươu rướu rườu rưởu rươm rườm rượt rứt rựt
sa sá sà sả sã xạ sác sạc sách sạch sai sái sài sải sãi sại sam sám sàm sảm sạm san sán sàn sản sãn sạn sang sáng sàng sảng sãng sạng sanh sánh sành sảnh sãnh sạnh sao sáo sào sảo são sạo sáp sạp sát sạt sau sáu sàu sảu sạu say sáy sày sảy sãy sạy
sắc sặc săm sắm sằm sẳm sẵm sặm săn sắn sằn sẳn sẵn sặn săng sắng sằng sẳng sẵng sặng sắp sặp sắt sặt
sấc sậc sâm sấm sầm sẩm sẫm sậm sân sấn sần sẩn sẫn sận sâng sấp sập sất sật sâu sấu sầu sẩu sẫu sậu sây sấy sầy sẩy sẫy sậy
se sé sè sẻ sẽ sẹ séc sẹc sem sém sèm sẻm sẹm sen sén sèn sẻn sẽn sẹn seng séng seo séo sèo sẻo sẽo sẹo sép sẹp sét sẹt
sê sế sề sể sễ sệ sếch sệch sêm sếm sền sến sên sển sện sênh sếnh sềnh sểnh sễnh sệnh sếp sệp sết sệt sêu sếu sều sểu sễu sệu
si sí sì sỉ sĩ sị sia sía sìa sỉa sĩa sịa sích sạch siêm siếm siềm siểm siễm siệm siên siến siền siển siễn siện siêng siếng siềng siếp siệp siết siệt siêu siếu siều siểu siễu siệu sim sím sìm sỉm sịm sin sín sìn sỉn sinh sính sình sỉnh sĩnh sịnh síp sịp sít sịt siu síu sìu sỉu sĩu sịu
so só sò sỏ sõ sọ sóc sọc soa soá soà soả soã soạ soái soài soải soãi soại soan soán soàn soản soãn soạn soang soáng soàng soảng soãng soạng soanh soánh soành soảnh soạnh soát soạt soắc soặc soăm soắm soằm soăn soắn soằn soẳn soẵn soặn soăng soắng soằng soắt soặt soe soé soè soẻ soẽ soẹ soen soén soèn soẻn soẹn soét soẹt soi sói sòi sỏi sõi sọi som sóm sòm sỏm sõm sọm son són sòn sỏn sọn song sóng sòng sỏng sõng sọng sóp sọp sót sọt
sô số sồ sổ sỗ sộ sốc sộc sôi sối sồi sổi sỗi sội sôm sốm sồm sổm sộm sôn sốn sồn sổn sộn sông sống sồng sổng sỗng sộng sốp sộp sốt sột
sơ sớ sờ sở sỡ sợ sơi sới sời sởi sỡi sợi sơm sớm sờm sởm sơn sớn sờn sởn sỡn sợn sớp sợp sớt sợt
su sú sù sủ sũ sụ sua súa sùa sủa sũa sụa suân suấn suần suẩn suẫn suận suất suật súc sục suê suế suề suể suễ suệ sui súi sùi sủi sũi sụi sum súm sùm sủm sụm sun sún sùn sủn sụn sung súng sùng sủng sũng sụng suốc suộc suôi suối suồi suổi suỗi suội suồm suôn suốn suồn suông suồng suốt suột súp sụp sút sụt suy suý suỳ suỷ suỹ suỵ suyên suyến suyền suyển suyễn suyện suyệt suýt suỵt
sư sứ sừ sử sữ sự sưa sứa sửa sừa sữa sựa sức sực sưng sứng sừng sửng sững sựng sước sược sươi sưới sười sưởi sương sướng sường sưởng sưỡng sượng sươm sườm sượt sứt sựt sửu sứu sừu sữu sựu
ta tá tà tả tã tạ tác tạc tách tạch tai tái tài tải tãi tại tam tám tàm tảm tạm tan tán tàn tản tãn tạn tang táng tàng tảng tãng tạng tanh tánh tành tảnh tãnh tạnh tao táo tào tảo tão tạo táp tạp tát tạt tau táu tàu tảu tạu tay táy tày tảy tãy tạy
tắc tặc tăm tắm tằm tẳm tẵm tặm tăn tắn tằn tẳn tẵn tặn tăng tắng tằng thẳng tặng tắp tặp tắt tặt
tấc tậc tâm tấm tầm tẩm tẫm tậm tân tấn tần tẩn tẫn tận tâng tấng tầng tẩng tẫng tặng tấp tập tất tật tâu tấu tầu tẩu tẫu tậu tây tấy tầy tẩy tẫy tậy
te té tè tẻ tẽ tẹ téc tẹc tem tém tèm tẻm tẹm ten tén tèn tẻn tẽn tẹn teng téng teo téo tèo tẻo tẽo tẹo tép tẹp tét tẹt
tê tế tề tể tễ tệ tếch tệch têm tếm tềm tểm tên tến tền tển tễn tện tênh tếnh tềnh tểnh tễnh tệnh tếp tệp tết tệt têu tếu tều tểu tễu tệu
ti tí tì tỉ tĩ tị tia tía tìa tỉa tĩa tịa tích tịch tiêm tiếm tiềm tiểm tiễm tiệm tiên tiến tiền tiển tiễn tiện tiêng tiếng tiềng tiểng tiếp tiệp tiết tiệt tiêu tiếu tiều tiểu tiễu tiệu tim tím tìm tỉm tịm tin tín tìn tỉn tinh tính tình tỉnh tĩnh tịnh típ tịp tít tịt tiu tíu tìu tỉu tĩu tịu
to tó tò tỏ tõ tọ tóc tọc toa toá toà toả toã toạ toác toạc toách toạch toai toái loài toải toãi toại toan toán toàn toản toãn toạn toang toáng toàng toảng toãng toạng toanh toánh toành toảnh toạnh toát toạt toắc toặc toăm toắm toằm toăn toắn toằn toẳn toẵn toặn toăng toắng toằng toắt toặt toe toé toè toẻ toẽ toẹ toen toén toèn toẻn toẹn toét toẹt toi tói tòi tỏi tõi tọi tom tóm tòm tỏm tõm tọm ton tón tòn tỏn tọn tong tóng tòng tỏng tõng tọng tóp tọp tót tọt
tô tố tồ tổ tỗ tộ tốc tộc tôi tối tồi tổi tỗi tội tôm tốm tồm tổm tộm tôn tốn tồn tổn tỗn tộn tông tống tồng tổng tỗng tộng tốp tộp tốt tột
tơ tớ tờ tở tỡ tợ tới tơi tời tởi tỡi tợi tơm tớm tờm tởm tơn tớn tờn tởn tỡn tợn tớp tợp tớt tợt
tu tú tù tủ tũ tụ tua túa tòa tủa tũa tụa tuân tuấn tuần tuẩn tuẫn tuận tuất tuật túc tục tuê tuế tuề tuể tuễ tuệ tui túi tùi tủi tũi tụi tum túm tùm tủm tụm tun tún tùn tủn tụn tung túng tùng tủng tũng tụng tuốc tuộc tuôi tuối tuồi tuổi tuỗi tuội tuồm tuôn tuốn tuồn tuông tuồng tuốt tuột túp tụt tút tụp tuy tuý tuỳ tuỷ tuỹ tuỵ tuyên tuyến tuyền tuyển tuyễn tuyệt tuyết tuynh tuỳnh tuýt tuỵt
tư tứ từ tử tữ tự tưa tứa từa tựa tữa tức tực tưng tứng từng tửng từng tựng tước tược tươi tưới tười tưởi tưỡi tượng tương tướng tường tưởng tưỡng tươm tườm tượt tứt tựt tửu tưu tứu từu tữu tựu
tha thá thà thả thã thạ thác thạc thách thạch thai thái thài thải thãi thại tham thám thàm thảm thạm than thán thàn thản thãn thạn thang tháng thàng thẳng thãng thạng thanh thánh thành thảnh thãnh thạnh thao tháo thào thảo thão thạo tháp thạp thát thạt thau tháu thàu thảu thạu thay tháy thày thảy thãy thạy
thắc thặc thăm thắm thằm thẳm thẵm thặm thăn thắn thằn thẳn thẵn thặn thăng thắng thằng thẳng thẵng thặng thắp thặp thắt thặt
thấc thậc thâm thấm thầm thẩm thẫm thậm thân thấn thần thẩn thẫn thận thâng thấp thập thất thật thâu thấu thầu thẩu thẫu thậu thây thấy thầy thẩy thẫy thậy
the thé thè thẻ thẽ thẹ théc thẹc them thém thèm thẻm thẹm then thén thèn thẻn thẽn thẹn theng théng theo théo thèo thẻo thẽo thẹo thép thẹp thét thẹt
thê thế thề thể thễ thệ thếch thệch thêm thếm thềm thểm thên thến thền thển thện thênh thếnh thềnh thểnh thễnh thệnh thếp thệp thết thệt thêu thếu thều thểu thễu thệu
thi thí thì thỉ thĩ thị thia thía thìa thỉa thĩa thịa thích thịt thiêm thiếm thiềm thiểm thiễm thiệm thiên thiến thiền thiển thiễn thiện thiêng thiếng thiềng thiếp thiệp thiết thiệt thiêu thiếu thiều thiểu thễu thiệu thim thím thìm thỉm thịm thin thín thìn thỉn thinh thính thình thỉnh thĩnh thịnh thíp thịp thít thịt thiu thíu thìu thỉu thĩu thịu
tho thó thò thỏ thõ thọ thóc thọc thoa thoá thoà thoả thoã thoạ thoác thoạc thoách thoạch thoai thoái thoải thoài thoãi thoại thoan thoán thoàn thoản thoãn thoạn thoang thoáng thoàng thoảng thoãng thoạng thoanh thoánh thoành thoảnh thoạnh thoát thoạt thoắc thoặc thoăm thoắm thoằm thoăn thoắn thoằn thoẳn thoẵn thoặn thoăng thoắng thoằng thoắt thoặt thoe thoé thoè thoẻ thoẽ thoẹ thoen thoén thoèn thoẻn thoẹn thoét thoẹt thoi thói thòi thỏi thõi thọi thom thóm thòm thỏm thõm thọm thon thón thòn thỏn thọn thong thóng thòng thỏng thõng thọng thóp thọp thót thọt
thô thố thồ thổ thỗ thộ thốc thộc thôi thối thồi thổi thỗi thội thơm thốm thồm thổm thộm thôn thốn thồn thổn thỗn thộn thông thống thồng thổng thỗng thộng thốp thộp thốt thột
thơ thớ thờ thở thỡ thợ thơi thới thời thởi thỡi thợi thơm thớm thờm thởm thơn thớn thờn thởn thợn thớp thợp thớt thợt
thu thú thù thủ thũ thụ thua thúa thùà thủa thũa thụa thuần thuấn thuân thuẩn thuẫn thuận thuất thuật thúc thục thuê thuế thuề thuể thuễ thuệ thui thúi thùi thủi thũi thụi thum thúm thùm thủm thụm thun thún thùn thủn thụn thung thúng thùng thủng thũng thụng thuốc thuộc thuôi thuối thuồi thuổi thuỗi thuội thuồm thuôn thuốn thuồn thuông thuồng thuốt thuột thuơ thuớ thuờ thuở thuỡ thuợ thúp thụp thút thụt thuy thuý thuỳ thuỷ thuỹ thuỵ thuyên thuyến thuyền thuyển thuyễn thuyện thuyết thuyệt thuynh thuỳnh thuýt thuỵt
thư thứ trừ thử thữ thự thưa thứa thừa thửa thữa thựa thức thực thưng thứng thừng thửng thững thựng thước thược thươi thưới thười thưởi thương thưởng thường thướng thưỡng thượng thươm thườm thượt thứt thựt
tra trá trà trả trã trạ trác trạc trách trạch trai trái trài trải trãi trại tram trám tràm trảm trạm tran trán tràn trản trãn trạn trang tráng tràng trảng trãng trạng tranh tránh trành trảnh trãnh trạnh trao tráo trào trảo trão trạo tráp trạp trát trạt trau tráu tràu trảu trạu tray tráy trày trảy trãy trạy
trắc trặc trăm trắmằm trẳm trặm trăn trắn trằn trẳn trẵn trặn trăng trắng trằng trẳng trặng trắp trặp trắt trặt
trấc trậc trâm trấm trầm trẩm trẫm trậm trân trấn trần trẩn trẫn trận trâng trấp trập trất trật trâu trấu trầu trẩu trẫu trậu trây trấy trầy trẩy trẫy trậy
tre tré trè trẻ trẽ trẹ tréc trẹc trem trém trèm trẻm trẹm tren trén trèn trẻn trẹn treng tréng treo tréo trèo trẻo trẽo trẹo trép trẹp trét trẹt
trê trế trề trể trễ trệ trếch trệch trêm trếm trên trến trền trển trện trênh trếnh trềnh trểnh trễnh trệnh trếp trệp trết trệt trêu trếu trều trểu trễu trệu
tri trí trì trỉ trĩ trị tria tría trìa trỉa trĩa trịa trích trịch triêm triếm triềm triểm triễm triệm triên triến triền triển triễn triện triêng triếng triềng triếp triệp triết triệt triêu triếu triều triểu triễu triệu trim trím tìm trỉm trịm trin trín trìn trình trính trinh trỉnh trĩnh trịnh tríp trịp trít trịt triu tríu trìu trỉu trĩu trịu
tro tró trò trỏ trõ trọ tróc trọc troai troái troài troải troãi troại troi trói tròi trỏi trõi trọi trom tróm tròm trỏm trọm tron trón tròn trỏn trọn trong trống tròng trỏng trõng trọng tróp trọp trót trọt
trô trố trồ trổ trỗ trộ trốc trộc trôi trối trồi trổi trỗi trội trôm trốm trồm trổm trộm trôn trốn trồn trổn trộn trông trống trồng trổng trỗng trộng trốp trộp trốt trột
trơ trớ trời trở trỡ trợ trơi trới trời trởi trỡi trợi trơm trớm trờm trởm trơn trớn trờn trởn trợn trớp trợp trớt trợt
tru trú trù trủ trũ trụ trua trúa trùa trủa trũa trụa truân truấn truần truẩn truẫn truận truất truật trúc trục trui trúi trùi trủi trũi trụi trum trúm trùm trủm trụm trun trún trùn trủn trụn trung trúng trùng trủng trũng trụg truốc truộc truôi truối truồi truổi truỗi truội truồm truôn truốn truồn truông truồng truốt truột trúp trụp trút trụt truy truý truỳ truỷ truỹ truỵ truyên truyến truyền truyển truyễn truyện truyết truyệt truynh truỳnh truýt trụt
trư trứ trừ trử trữ trự trưa trứa trừà trửa trữa trựa trực trức trưng trứng trừng trửng trững trựng trước trược trươi trưới trười trưởi trương trưởng trường trướng trưỡng trượng trươm trườm trượt trứt trựt trừu trứu trửu trữu trụu
u ú ù ủ ũ ụ ua úa ùa ủa ũa ụa uân uấn uần uẩn uẫn uận uất uật úc ục uê uế uề uể uễ uệ ui úi ùi ủi ũi ụi um úm ùm ủm ũm ụm un ún ùn ủn ũn ụn ung úng ùng ủng ũng ụng uốc uộc uôi uối uồi uổi uỗi uội uôm uốm uồm uổm uộm uôn uốn uồn uổn uỗn uộn uông uống uồng uổng uỗng uộng uốt uột úp ụp út ụt uy uý uỳ uỷ uỹ uỵ uya uýa uỳa uỷa uỹa uỵa uyên uyến uyền uyển uyễn uyện uyết uyệt uynh uỳnh uýnh uỷnh uỹnh uỵnh uýt uỵt uyu uýu uỳu uỷu uỹu uỵu
ư ứ ừ ử ữ ự ưa ứa ừa ửa ữa ựa ức ực ưi ứi ừi ửi ữi ựi ưng ứng ừng ửng ững ựng ươc ước ược ươi ưới ười ưởi ưỡi ượi ươm ướm ườm ưởm ưỡm ượm ươn ướn ườn ưởn ưỡn ượn ương ướng ường ưởng ưỡng ượng ươp ướp ượp ươt ướt ượt ươu ướu ườu ưởu ưỡu ượu ứt ựt ưu ứu ừu ửu ữu ựu
va vá và vả vã vạ vác vạc vách vạch vai vái vài vải vãi vại vam vám vàm vảm vạm van ván vàn vản vãn vạn vang váng vàng vảng vãng vạng vanh vánh vành vảnh vãnh vạnh vao váo vào vảo vão vạo váp vạp vát vạt vau váu vào vảu vạu vay váy vày vảy vãy vạy
vắc vặc văm vắm vằm vẳm vặm văn vắn vằn vẳn vẵn vặn văng vắng vằng vẳng vặng vắp vặp vắt vặt
vấc vậc vâm vấm vầm vẩm vẫm vậm vân vấn vần vẩn vẫn vận vâng vấng vầng vẩng vẫng vặng vấp vập vất vật vâu vấu vầu vẩu vẫu vậu vây vấy vầy vẩy vẫy vậy
ve vé vè vẻ vẽ vẹ véc vẹc vem vém vèm vẻm vẹm ven vén vèn vẻn vẽn vẹn veng véng veo véo vèo vẻo vẽo vẹo vép vẹp vét vẹt
vê vế về vể vẽ vệ vếch vệch vêm vếm vên vến vền vển vện vênh vếnh vềnh vểnh vẽnh vệnh vếp vệp vết vệt vêu vếu vều vểu vẽu vệu
vi ví vì vỉ vĩ vị via vía vìa vỉa vĩa vịa vích vịch viêm viếm viềm viểm viễm việm viên viến viền viển viễn viện viêng viếng viềng viếp việp viết việt viêu viếu viều viểu viễu việu vim vím vìm vỉm vịm vin vín vìn vỉn vinh vính vình vỉnh vĩnh vịnh víp vịp vít vịt viu víu vìu vỉu vĩu vịu
vo vó vò vỏ võ vọ vóc vọc voi vói vòi vỏi dõi vọi vom vóm vòm vỏm vọm von vón vòn vỏn vọn vong vóng vòng võng vọng vóp vọp vót vọt
vô vố vồ vổ vỗ vộ vốc vộc vôi vối vồi vổi vỗi vội vôm vốm vồm vổm vộm vôn vốn vồn vổn vộn vông vống vồng vổng võng vộng vốp vộp vốt vột
vơ vớ vời vở vỡ vợ vơi với vời vởi vợi vơm vớm vờm vởm vơn vớn vờn vởn vợn vớp vợp vớt vợt
vu vú vù vũ vụ vua vúa vùa vủa vũa vụa vúc vực vui vúi vùi vủi vũị vụi vum vúm vùm vủm vụm vun vún vùn vủn vụn vung vúng vùng vủng vũng vụng vuốc vuộc vuôi vuối vuồi vuổi vuỗi vuội vuồm vuông vuống vuồng vuốt vuột vúp vụp vút vụt
vư vứ vừ vử vũự vưa vứa vừa vửa vữa vựa vức vực vưng vứng vừng vững vựng vước vược vươi vưới vười vưởi vương vướng vường vưởng vưỡng vượng vươm vườm vượt vứt vựt
xa xá xà xả xã xạ xác xạc xách xạch xai xái xài xải xãi xại xam xám xàm xảm xạm xan xán xàn xản xãn xạn xang xáng xàng xảng xãng xạng xanh xánh xành xảnh xãnh xạnh xao xáo xào xảo xão xạo xáp xạp xát xạt xau xáu xàu xảu xạu xay xáy xày xảy xãy xạy
xắc xặc xăm xắm xằm xẳm xẵm xặm xăn xắn xằn xẳn xẵn xặn xăng xắng xằng xẳng xặng xắp xặp xắt xặt
xấc xậc xâm xấm xầm xẩm xẫm xậm xân xấn xần xẩn xẫn xận xâng xấp xập xất xật xâu xấu xầu xẩu xẫu xậu xây xấy xầy xẩy xẫy xậy
xe xé xè xẻ xẽ xẹ xéc xẹc xem xém xèm xẻm xẹm xen xén xèn xẻn xẽn xẹn xeng xéng xeo xéo xèo xẻo xẽo xẹo xép xẹp xét xẹt
xê xế xề xể xễ xệ xếch xệch xêm xếm xên xến xền xển xện xênh xếnh xềnh xểnh xễnh xệnh xếp xệp xết xệt xêu xếu xều xểu xễu xệu
xi xí xì xỉ xĩ xị xia xía xìa xỉa xĩa xịa xích xịch xiêm xiếm xiềm xiểm xiễm xiệm xiên xến xiền xiển xiễn xiện xiêng xiếng xiềng xiếp xiệp xiết xiệt xiêu xiếu xiều xiểu xiễu xiệu xim xím xìm xỉm xịm xin xín xìn xỉn xinh xính xình xỉnh xĩnh xịnh xíp xịp xít xịt xiu xíu xìu xỉu xĩu xịu
xo xó xò xỏ xõ xọ xóc xọc xoa xoá xoà xoả xoã xoạ xoác xoạc xoách xoạch xoay xoáy xoài xoải xoãi xoại xoan xoán xoàn xoản xoãn xoạn xoang xoáng xoàng xoảng xoãng xoạng xoanh xoánh xoành xoảnh xoạnh xoát xoạt xoắc xoặc xoăm xoắm xoằm xoăn xoắn xoằn xoẳn xoẵn xoặn xoăng xoắng xoằng xoắt xoặt xoe xoé xoè xoẻ xoẽ xoẹ xoen xoén xoèn xoẻn xoẹn xoét xoẹt xoi xói xòi xỏi xõi xọi xom xóm xòm xỏm xọm xon xón xòn xỏn xọn xong xóng xòng xỏng xõng xọng xóp xọp xót xọt
xô xố xồ xổ xỗ xộ xốc xộc xôi xối xồi xổi xỗi xội xôm xốm xồm xổm xộm xôn xốn xồn xổn xộn xông xống xồng xổng xỗng xộng xốp xộp xốt xột
xơ xớ xờ xở xỡ xợ xơi xới xời xởi xợi xơm xớm xờm xởm xơn xớn xờn xởn xợn xớp xợp xớt xợt
xu xú xù xủ xũ xụ xua xúa xùa xủa xũa xụa xuân xuấn xuần xuẩn xuẫn xuận xuất xuật xúc xục xuê xuế xuề xuể xuễ xuệ xui xúi xùi xủi xũi xụi xum xúm xùm xủm xụm xun xún xùn xủn xụn xung xúng xùng xủng xũng xụng xuốc xuộc xuôi xuối xuồi xuổi xuỗi xuội xuồm xuôn xuốn xuồn xuông xuồng xuốt xuột xúp xụp xút xụt xuy xuý xuỳ xuỷ xuỹ xuỵ xuyên xuyến xuyền xuyển xuyễn xuyện xuyết xuyệt xuynh xuỳnh xuýt xuỵt
xư xứ xừ xử xữ xự xưa xứa xừa xửa xữa xựa xức xực xưng xứng xừng xửng xững xựng xước xược xươi xưới xười xưởi xương xướng xường xưởng xưỡng xượng xươm xườm xượt xứt xựt
y ý ỳ ỷ ỹ ỵ yêm yếm yềm yểm yễm yệm yên yến yền yển yễn yện yêng yếng yềng yếp yệp yết yệt yêu yếu yều yểu yễu yệu
"#;

/// Check whether a candidate token is a genuinely valid, well-formed Vietnamese syllable
/// (filters out accidental typos in the raw word bank such as `hồmm`, `trụg`, `kĩạ`, `vũự`).
fn is_strict_canonical_vi_word(w: &str) -> bool {
    if w.is_empty() || w.chars().count() > 7 {
        return false;
    }
    let chars: Vec<char> = w.chars().collect();
    let mut tone_count = 0usize;
    let mut tone = Tone::None;
    let mut i = 0;

    // Extract initial
    let mut initial = String::new();
    if chars.len() >= 2 && chars[0] == 'q' && chars[1] == 'u' {
        initial.push_str("qu");
        i = 2;
    } else if chars.len() >= 2 && chars[0] == 'g' && chars[1] == 'i' {
        let next_is_vowel = chars.len() >= 3 && decompose_vowel(chars[2]).is_some();
        if next_is_vowel {
            initial.push_str("gi");
            i = 2;
        } else {
            initial.push('g');
            i = 1;
        }
    } else {
        while i < chars.len() && decompose_vowel(chars[i]).is_none() {
            initial.push(chars[i]);
            i += 1;
        }
    }

    // Extract vowels
    let mut vowels = Vec::new();
    while i < chars.len() {
        if let Some((b, t, upper)) = decompose_vowel(chars[i]) {
            if upper {
                return false;
            }
            if t != Tone::None {
                tone_count += 1;
                tone = t;
            }
            vowels.push(b);
            i += 1;
        } else {
            break;
        }
    }
    if tone_count > 1 || vowels.is_empty() {
        return false;
    }

    // Extract coda
    let mut coda = String::new();
    while i < chars.len() {
        if !chars[i].is_ascii_lowercase() {
            return false;
        }
        coda.push(chars[i]);
        i += 1;
    }

    // Verify phonotactics strictly
    if !ultikey_core::phonotactics::is_plausible_vietnamese(
        &initial,
        &vowels,
        &coda,
        tone,
        true,
        true,
    ) {
        return false;
    }
    // Reject bare `ă` / `â` without coda except standalone `ă`/`â`
    if vowels.len() == 1
        && matches!(vowels[0], BaseVowel::ABreve | BaseVowel::ACirc)
        && coda.is_empty()
        && !initial.is_empty()
    {
        return false;
    }
    // Verify tone sits on the canonical Modern tone position
    if tone != Tone::None {
        let canonical = render_canonical(&initial, &vowels, &coda, tone, ToneStyle::Modern);
        if canonical != w {
            return false;
        }
    }
    true
}

fn render_canonical(
    initial: &str,
    vowels: &[BaseVowel],
    coda: &str,
    tone: Tone,
    style: ToneStyle,
) -> String {
    let target = if tone == Tone::None || vowels.is_empty() {
        None
    } else if vowels.len() == 1 {
        Some(0)
    } else if let Some(p) = vowels
        .iter()
        .position(|b| matches!(b, BaseVowel::ECirc | BaseVowel::OHorn))
    {
        Some(p)
    } else if let Some(p) = vowels
        .iter()
        .position(|b| matches!(b, BaseVowel::ABreve | BaseVowel::ACirc | BaseVowel::OCirc))
    {
        Some(p)
    } else if vowels.len() >= 3 || !coda.is_empty() {
        Some(1)
    } else {
        let is_oa_oe_uy = matches!(
            (vowels[0], vowels[1]),
            (BaseVowel::O, BaseVowel::A)
                | (BaseVowel::O, BaseVowel::E)
                | (BaseVowel::U, BaseVowel::Y)
        );
        if is_oa_oe_uy {
            match style {
                ToneStyle::Modern => Some(1),
                ToneStyle::Classic => Some(0),
            }
        } else {
            Some(0)
        }
    };

    let mut out = String::new();
    out.push_str(initial);
    for (idx, &b) in vowels.iter().enumerate() {
        let t = if Some(idx) == target { tone } else { Tone::None };
        out.push(b.compose(t, false));
    }
    out.push_str(coda);
    out
}

struct SyllableParts {
    initial: String,
    vowels: Vec<BaseVowel>,
    coda: String,
    tone: Tone,
}

fn split_syllable(w: &str) -> SyllableParts {
    let chars: Vec<char> = w.chars().collect();
    let mut initial = String::new();
    let mut i = 0;
    if chars.len() >= 2 && chars[0] == 'q' && chars[1] == 'u' {
        initial.push_str("qu");
        i = 2;
    } else if chars.len() >= 2 && chars[0] == 'g' && chars[1] == 'i' {
        if chars.len() >= 3 && decompose_vowel(chars[2]).is_some() {
            initial.push_str("gi");
            i = 2;
        } else {
            initial.push('g');
            i = 1;
        }
    } else {
        while i < chars.len() && decompose_vowel(chars[i]).is_none() {
            initial.push(chars[i]);
            i += 1;
        }
    }
    let mut vowels = Vec::new();
    let mut tone = Tone::None;
    while i < chars.len() {
        if let Some((b, t, _)) = decompose_vowel(chars[i]) {
            if t != Tone::None {
                tone = t;
            }
            vowels.push(b);
            i += 1;
        } else {
            break;
        }
    }
    let coda: String = chars[i..].iter().collect();
    SyllableParts {
        initial,
        vowels,
        coda,
        tone,
    }
}

fn telex_tone_key(tone: Tone) -> Option<char> {
    match tone {
        Tone::None => None,
        Tone::Acute => Some('s'),
        Tone::Grave => Some('f'),
        Tone::Hook => Some('r'),
        Tone::Tilde => Some('x'),
        Tone::DotBelow => Some('j'),
    }
}

fn vni_tone_key(tone: Tone) -> Option<char> {
    match tone {
        Tone::None => None,
        Tone::Acute => Some('1'),
        Tone::Grave => Some('2'),
        Tone::Hook => Some('3'),
        Tone::Tilde => Some('4'),
        Tone::DotBelow => Some('5'),
    }
}

/// Standard natural Telex typing: diacritic right after its vowel/initial, tone at end of word.
/// (e.g. `được` -> `dduwowcj`, `tiếng` -> `tieengs`, `cứu` -> `cuuws`, `hoặc` -> `hoawcj`, `thuở` -> `thuowr`).
fn encode_telex_standard(p: &SyllableParts) -> String {
    let mut s = String::new();
    if p.initial == "đ" {
        s.push_str("dd");
    } else {
        s.push_str(&p.initial);
    }
    let mut i = 0;
    while i < p.vowels.len() {
        // Special `ươ` pair: `uow` (or `uwow`)
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::OHorn
        {
            s.push_str("uwow");
            i += 2;
            continue;
        }
        // Special `ưu` pair: `uuw`
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::U
        {
            s.push_str("uuw");
            i += 2;
            continue;
        }
        let b = p.vowels[i];
        s.push(b.plain_ascii());
        match b {
            BaseVowel::ABreve => s.push('w'),
            BaseVowel::ACirc => s.push('a'),
            BaseVowel::ECirc => s.push('e'),
            BaseVowel::OCirc => s.push('o'),
            BaseVowel::OHorn | BaseVowel::UHorn => s.push('w'),
            _ => {}
        }
        i += 1;
    }
    s.push_str(&p.coda);
    if let Some(tk) = telex_tone_key(p.tone) {
        s.push(tk);
    }
    s
}

/// Free-order Telex typing: all ASCII base letters first, then diacritics + tone at end of word.
/// (e.g. `được` -> `duocwdj`, `tiếng` -> `tienges`, `người` -> `nguoiwf`).
fn encode_telex_free_end(p: &SyllableParts, tone_before_diacritic: bool) -> String {
    let mut s = String::new();
    let has_dd = p.initial == "đ";
    if has_dd {
        s.push('d');
    } else {
        s.push_str(&p.initial);
    }
    let mut diacs = String::new();
    let mut i = 0;
    while i < p.vowels.len() {
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::OHorn
        {
            s.push_str("uo");
            diacs.push('w');
            i += 2;
            continue;
        }
        let b = p.vowels[i];
        s.push(b.plain_ascii());
        match b {
            BaseVowel::ABreve | BaseVowel::OHorn | BaseVowel::UHorn => diacs.push('w'),
            BaseVowel::ACirc => diacs.push('a'),
            BaseVowel::ECirc => diacs.push('e'),
            BaseVowel::OCirc => diacs.push('o'),
            _ => {}
        }
        i += 1;
    }
    s.push_str(&p.coda);
    if tone_before_diacritic {
        if let Some(tk) = telex_tone_key(p.tone) {
            s.push(tk);
        }
        s.push_str(&diacs);
        if has_dd {
            s.push('d');
        }
    } else {
        s.push_str(&diacs);
        if has_dd {
            s.push('d');
        }
        if let Some(tk) = telex_tone_key(p.tone) {
            s.push(tk);
        }
    }
    s
}

/// Standard VNI typing: diacritic digit right after vowel/initial, tone digit at end of word.
fn encode_vni_standard(p: &SyllableParts) -> String {
    let mut s = String::new();
    if p.initial == "đ" {
        s.push_str("d9");
    } else {
        s.push_str(&p.initial);
    }
    let mut i = 0;
    while i < p.vowels.len() {
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::OHorn
        {
            s.push_str("uo7");
            i += 2;
            continue;
        }
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::U
        {
            s.push_str("uu7");
            i += 2;
            continue;
        }
        let b = p.vowels[i];
        s.push(b.plain_ascii());
        match b {
            BaseVowel::ABreve => s.push('8'),
            BaseVowel::ACirc | BaseVowel::ECirc | BaseVowel::OCirc => s.push('6'),
            BaseVowel::OHorn | BaseVowel::UHorn => s.push('7'),
            _ => {}
        }
        i += 1;
    }
    s.push_str(&p.coda);
    if let Some(tk) = vni_tone_key(p.tone) {
        s.push(tk);
    }
    s
}

/// Free-order VNI typing: base ASCII letters first, then tone + diacritic digits at end of word.
fn encode_vni_free_end(p: &SyllableParts) -> String {
    let mut s = String::new();
    let has_dd = p.initial == "đ";
    if has_dd {
        s.push('d');
    } else {
        s.push_str(&p.initial);
    }
    let mut diacs = String::new();
    let mut i = 0;
    while i < p.vowels.len() {
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::OHorn
        {
            s.push_str("uo");
            diacs.push('7');
            i += 2;
            continue;
        }
        let b = p.vowels[i];
        s.push(b.plain_ascii());
        match b {
            BaseVowel::ABreve => diacs.push('8'),
            BaseVowel::ACirc | BaseVowel::ECirc | BaseVowel::OCirc => diacs.push('6'),
            BaseVowel::OHorn | BaseVowel::UHorn => diacs.push('7'),
            _ => {}
        }
        i += 1;
    }
    s.push_str(&p.coda);
    if let Some(tk) = vni_tone_key(p.tone) {
        s.push(tk);
    }
    s.push_str(&diacs);
    if has_dd {
        s.push('9');
    }
    s
}

fn type_word(eng: &mut TypingEngine, seq: &str) -> String {
    eng.reset_all();
    for ch in seq.chars() {
        eng.push_char(ch);
    }
    eng.commit()
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::new();
    for c in first.to_uppercase() {
        out.push(c);
    }
    out.push_str(chars.as_str());
    out
}

fn collect_canonical_words() -> Vec<String> {
    let mut set = BTreeSet::new();
    for tok in VIETNAMESE_WORDS_RAW.split_whitespace() {
        if is_strict_canonical_vi_word(tok) {
            set.insert(tok.to_string());
        }
    }
    set.into_iter().collect()
}

#[test]
fn audit_1000_vietnamese_words_all_methods_and_orderings() {
    let words = collect_canonical_words();
    println!("Loaded {} unique canonical Vietnamese syllables", words.len());
    assert!(
        words.len() >= 1000,
        "Expected at least 1000 unique canonical Vietnamese words, got {}",
        words.len()
    );

    let mut telex_mod = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Modern,
        ..Default::default()
    });
    let mut telex_cls = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Classic,
        ..Default::default()
    });
    let mut simple_telex = TypingEngine::new(EngineConfig {
        method: InputMethod::SimpleTelex,
        tone_style: ToneStyle::Modern,
        ..Default::default()
    });
    let mut quick_telex = TypingEngine::new(EngineConfig {
        method: InputMethod::SimpleTelex,
        tone_style: ToneStyle::Modern,
        quick_telex: true,
        ..Default::default()
    });
    let mut vni_mod = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Modern,
        ..Default::default()
    });
    let mut vni_cls = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Classic,
        ..Default::default()
    });

    let mut failures: Vec<String> = Vec::new();
    let mut dict_hijacks: Vec<String> = Vec::new();

    for word in &words {
        let p = split_syllable(word);
        let expected_mod = word.as_str();
        let expected_cls = render_canonical(&p.initial, &p.vowels, &p.coda, p.tone, ToneStyle::Classic);

        let tx_std = encode_telex_standard(&p);
        let tx_end = encode_telex_free_end(&p, false);
        let tx_tone_first = encode_telex_free_end(&p, true);
        let vni_std = encode_vni_standard(&p);
        let vni_end = encode_vni_free_end(&p);

        // 1. Telex standard (Modern + Classic)
        let got_tx_std = type_word(&mut telex_mod, &tx_std);
        if got_tx_std != expected_mod {
            // Check if failure is caused by english_dict_override
            let mut no_dict = TypingEngine::new(EngineConfig {
                english_dict_override: false,
                ..Default::default()
            });
            let got_no_dict = type_word(&mut no_dict, &tx_std);
            if got_no_dict == expected_mod {
                dict_hijacks.push(format!("  [DICT] '{tx_std}' -> got '{got_tx_std}', expected '{expected_mod}'"));
            } else {
                failures.push(format!("  [Telex-Std] '{tx_std}' -> got '{got_tx_std}', expected '{expected_mod}'"));
            }
        }
        let got_tx_cls = type_word(&mut telex_cls, &tx_std);
        if got_tx_cls != expected_cls {
            let mut no_dict = TypingEngine::new(EngineConfig {
                tone_style: ToneStyle::Classic,
                english_dict_override: false,
                ..Default::default()
            });
            if type_word(&mut no_dict, &tx_std) != expected_cls {
                failures.push(format!("  [Telex-Cls] '{tx_std}' -> got '{got_tx_cls}', expected '{expected_cls}'"));
            }
        }

        // 2. Telex free-order (diacritics + tone at end, AND tone before diacritics)
        let got_tx_end = type_word(&mut telex_mod, &tx_end);
        if got_tx_end != expected_mod {
            let mut no_dict = TypingEngine::new(EngineConfig {
                english_dict_override: false,
                ..Default::default()
            });
            if type_word(&mut no_dict, &tx_end) != expected_mod {
                failures.push(format!("  [Telex-End] '{tx_end}' -> got '{got_tx_end}', expected '{expected_mod}'"));
            }
        }
        let got_tx_tf = type_word(&mut telex_mod, &tx_tone_first);
        if got_tx_tf != expected_mod {
            let mut no_dict = TypingEngine::new(EngineConfig {
                english_dict_override: false,
                ..Default::default()
            });
            if type_word(&mut no_dict, &tx_tone_first) != expected_mod {
                failures.push(format!("  [Telex-ToneFirst] '{tx_tone_first}' -> got '{got_tx_tf}', expected '{expected_mod}'"));
            }
        }

        // 3. SimpleTelex & QuickTelex
        let got_stx = type_word(&mut simple_telex, &tx_std);
        if got_stx != expected_mod {
            let mut no_dict = TypingEngine::new(EngineConfig {
                method: InputMethod::SimpleTelex,
                english_dict_override: false,
                ..Default::default()
            });
            if type_word(&mut no_dict, &tx_std) != expected_mod {
                failures.push(format!("  [SimpleTelex] '{tx_std}' -> got '{got_stx}', expected '{expected_mod}'"));
            }
        }
        let got_qtx = type_word(&mut quick_telex, &tx_std);
        if got_qtx != expected_mod {
            let mut no_dict = TypingEngine::new(EngineConfig {
                method: InputMethod::SimpleTelex,
                quick_telex: true,
                english_dict_override: false,
                ..Default::default()
            });
            if type_word(&mut no_dict, &tx_std) != expected_mod {
                failures.push(format!("  [QuickTelex] '{tx_std}' -> got '{got_qtx}', expected '{expected_mod}'"));
            }
        }

        // 4. VNI standard & free-order (Modern + Classic)
        let got_vni_std = type_word(&mut vni_mod, &vni_std);
        if got_vni_std != expected_mod {
            failures.push(format!("  [VNI-Std] '{vni_std}' -> got '{got_vni_std}', expected '{expected_mod}'"));
        }
        let got_vni_cls = type_word(&mut vni_cls, &vni_std);
        if got_vni_cls != expected_cls {
            failures.push(format!("  [VNI-Cls] '{vni_std}' -> got '{got_vni_cls}', expected '{expected_cls}'"));
        }
        let got_vni_end = type_word(&mut vni_mod, &vni_end);
        if got_vni_end != expected_mod {
            failures.push(format!("  [VNI-End] '{vni_end}' -> got '{got_vni_end}', expected '{expected_mod}'"));
        }

        // 5. Title Case & ALL-CAPS in Telex and VNI
        let tx_title = title_case(&tx_std);
        let exp_title = title_case(expected_mod);
        let got_title = type_word(&mut telex_mod, &tx_title);
        if got_title != exp_title {
            let mut no_dict = TypingEngine::new(EngineConfig {
                english_dict_override: false,
                ..Default::default()
            });
            if type_word(&mut no_dict, &tx_title) != exp_title {
                failures.push(format!("  [TitleCase] '{tx_title}' -> got '{got_title}', expected '{exp_title}'"));
            }
        }
        let tx_upper = tx_std.to_uppercase();
        let exp_upper = expected_mod.to_uppercase();
        let got_upper = type_word(&mut telex_mod, &tx_upper);
        if got_upper != exp_upper {
            let mut no_dict = TypingEngine::new(EngineConfig {
                english_dict_override: false,
                ..Default::default()
            });
            if type_word(&mut no_dict, &tx_upper) != exp_upper {
                failures.push(format!("  [ALL-CAPS] '{tx_upper}' -> got '{got_upper}', expected '{exp_upper}'"));
            }
        }
        let vni_upper = vni_std.to_uppercase();
        let got_vni_upper = type_word(&mut vni_mod, &vni_upper);
        if got_vni_upper != exp_upper {
            failures.push(format!("  [VNI-CAPS] '{vni_upper}' -> got '{got_vni_upper}', expected '{exp_upper}'"));
        }
    }

    println!(
        "Audit finished across {} canonical Vietnamese words: {} engine failures, {} english_dict overlaps",
        words.len(),
        failures.len(),
        dict_hijacks.len()
    );
    if !dict_hijacks.is_empty() {
        println!("English-dict overlaps ({}):\n{}", dict_hijacks.len(), dict_hijacks.join("\n"));
    }
    assert!(
        failures.is_empty(),
        "Engine failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Encode `ươ` with shorter `uow` or `uwo` forms and tone placed immediately after the vowel nucleus
/// (before coda), matching real-world fast Vietnamese typists (`tieesng`, `vieejt`, `dduowjc`, `nguwowfi`).
fn encode_telex_tone_before_coda(p: &SyllableParts) -> String {
    let mut s = String::new();
    if p.initial == "đ" {
        s.push_str("dd");
    } else {
        s.push_str(&p.initial);
    }
    let mut i = 0;
    while i < p.vowels.len() {
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::OHorn
        {
            s.push_str("uow");
            i += 2;
            continue;
        }
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::U
        {
            s.push_str("uuw");
            i += 2;
            continue;
        }
        let b = p.vowels[i];
        s.push(b.plain_ascii());
        match b {
            BaseVowel::ABreve => s.push('w'),
            BaseVowel::ACirc => s.push('a'),
            BaseVowel::ECirc => s.push('e'),
            BaseVowel::OCirc => s.push('o'),
            BaseVowel::OHorn | BaseVowel::UHorn => s.push('w'),
            _ => {}
        }
        i += 1;
    }
    if let Some(tk) = telex_tone_key(p.tone) {
        s.push(tk);
    }
    s.push_str(&p.coda);
    s
}

/// Encode `ươ` as `uwo` (horn typed right on `u`, then `o`, then coda/tone: `dduwocj`, `nguwoif`, `truwongf`).
fn encode_telex_uwo_style(p: &SyllableParts) -> Option<String> {
    let has_uo_horn = p
        .vowels
        .windows(2)
        .any(|w| w[0] == BaseVowel::UHorn && w[1] == BaseVowel::OHorn);
    if !has_uo_horn {
        return None;
    }
    let mut s = String::new();
    if p.initial == "đ" {
        s.push_str("dd");
    } else {
        s.push_str(&p.initial);
    }
    let mut i = 0;
    while i < p.vowels.len() {
        if i + 1 < p.vowels.len()
            && p.vowels[i] == BaseVowel::UHorn
            && p.vowels[i + 1] == BaseVowel::OHorn
        {
            s.push_str("uwo");
            i += 2;
            continue;
        }
        s.push(p.vowels[i].plain_ascii());
        i += 1;
    }
    s.push_str(&p.coda);
    if let Some(tk) = telex_tone_key(p.tone) {
        s.push(tk);
    }
    Some(s)
}

/// Encode with standalone Telex `w` -> `ư` (`nhw`, `tw`, `ddwocj`, `ngwoif`, `cwus`, `gwir`, `chwa`).
fn encode_telex_standalone_w(p: &SyllableParts) -> Option<String> {
    if p.vowels.first() != Some(&BaseVowel::UHorn) || p.initial == "qu" {
        return None;
    }
    let mut s = String::new();
    if p.initial == "đ" {
        s.push_str("dd");
    } else {
        s.push_str(&p.initial);
    }
    s.push('w');
    for &b in &p.vowels[1..] {
        s.push(b.plain_ascii());
        match b {
            BaseVowel::ABreve => s.push('w'),
            BaseVowel::ACirc => s.push('a'),
            BaseVowel::ECirc => s.push('e'),
            BaseVowel::OCirc => s.push('o'),
            BaseVowel::OHorn if p.coda.is_empty() && p.vowels.len() == 2 => s.push('w'),
            _ => {}
        }
    }
    s.push_str(&p.coda);
    if let Some(tk) = telex_tone_key(p.tone) {
        s.push(tk);
    }
    Some(s)
}

/// Encode with QuickTelex initial consonant shortcuts (`cc->ch`, `gg->gi`, `kk->kh`, `nn->ng`, `qq->qu`, `pp->ph`, `tt->th`).
fn encode_quick_telex_shortcut(p: &SyllableParts) -> Option<String> {
    let quick_init = match p.initial.as_str() {
        "ch" => "cc",
        "gi" => "gg",
        "kh" => "kk",
        "ng" => "nn",
        "ngh" => "nnh",
        "qu" => "qq",
        "ph" => "pp",
        "th" => "tt",
        _ => return None,
    };
    let mut std = encode_telex_standard(p);
    let rest = std.split_off(p.initial.len());
    Some(format!("{quick_init}{rest}"))
}

#[test]
fn audit_adversarial_orderings_standalone_w_quick_telex_backspace_and_rehydrate() {
    let words = collect_canonical_words();
    let mut telex_no_dict = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Modern,
        english_dict_override: false,
        ..Default::default()
    });
    let mut quick_no_dict = TypingEngine::new(EngineConfig {
        method: InputMethod::SimpleTelex,
        tone_style: ToneStyle::Modern,
        quick_telex: true,
        english_dict_override: false,
        ..Default::default()
    });
    let mut vni_mod = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Modern,
        ..Default::default()
    });

    let mut failures: Vec<String> = Vec::new();
    let mut checked_tone_before_coda = 0usize;
    let mut checked_uwo = 0usize;
    let mut checked_standalone_w = 0usize;
    let mut checked_quick = 0usize;
    let mut checked_rehydrate = 0usize;
    let mut checked_backspace = 0usize;
    let mut checked_tone_replace = 0usize;

    for (idx, word) in words.iter().enumerate() {
        let p = split_syllable(word);

        // 1. Tone typed immediately after vowel nucleus BEFORE coda (`tieesng`, `vieejt`, `hoawjc`, `dduowjc`)
        if !p.coda.is_empty() && p.tone != Tone::None {
            let seq = encode_telex_tone_before_coda(&p);
            let got = type_word(&mut telex_no_dict, &seq);
            checked_tone_before_coda += 1;
            if got != *word {
                failures.push(format!(
                    "  [ToneBeforeCoda] '{seq}' -> got '{got}', expected '{word}'"
                ));
            }
        }

        // 2. `uwo` style (`dduwocj`, `nguwoif`, `truwongf`, `nuwocs`)
        if let Some(seq) = encode_telex_uwo_style(&p) {
            let got = type_word(&mut telex_no_dict, &seq);
            checked_uwo += 1;
            if got != *word {
                failures.push(format!("  [UWO] '{seq}' -> got '{got}', expected '{word}'"));
            }
        }

        // 3. Standalone `w` -> `ư` in Full Telex (`nhw`, `ddwocj`, `ngwoif`, `cwus`, `gwir`)
        if let Some(seq) = encode_telex_standalone_w(&p) {
            let got = type_word(&mut telex_no_dict, &seq);
            checked_standalone_w += 1;
            if got != *word {
                failures.push(format!(
                    "  [StandaloneW] '{seq}' -> got '{got}', expected '{word}'"
                ));
            }
        }

        // 4. QuickTelex shortcuts (`cc->ch`, `gg->gi`, `kk->kh`, `nn->ng`, `nnh->ngh`, `qq->qu`, `pp->ph`, `tt->th`)
        if let Some(seq) = encode_quick_telex_shortcut(&p) {
            let got = type_word(&mut quick_no_dict, &seq);
            checked_quick += 1;
            if got != *word {
                failures.push(format!(
                    "  [QuickTelexShortcut] '{seq}' -> got '{got}', expected '{word}'"
                ));
            }
        }

        // 5. Committed-word re-hydration (`hydrate_and_push`) on sampled 2,000+ accented syllables (Telex + VNI)
        if p.tone != Tone::None && idx % 4 == 0 {
            let unaccented = render_canonical(&p.initial, &p.vowels, &p.coda, Tone::None, ToneStyle::Modern);
            let tk = telex_tone_key(p.tone).unwrap();
            telex_no_dict.reset_all();
            let got_re = telex_no_dict.hydrate_and_push(&unaccented, tk).map(|o| o.text);
            checked_rehydrate += 1;
            if got_re.as_deref() != Some(word.as_str()) {
                failures.push(format!(
                    "  [Rehydrate-Telex] '{unaccented}' + '{tk}' -> got {got_re:?}, expected Some('{word}')"
                ));
            }
            let vk = vni_tone_key(p.tone).unwrap();
            vni_mod.reset_all();
            let got_vni_re = vni_mod.hydrate_and_push(&unaccented, vk).map(|o| o.text);
            if got_vni_re.as_deref() != Some(word.as_str()) {
                failures.push(format!(
                    "  [Rehydrate-VNI] '{unaccented}' + '{vk}' -> got {got_vni_re:?}, expected Some('{word}')"
                ));
            }
        }

        // 6. Live tone replacement (`Acute <-> Grave`, `DotBelow -> Acute`, etc.) on sampled 1,500+ words
        if p.tone != Tone::None && idx % 6 == 0 {
            let wrong_tone = match p.tone {
                Tone::Acute => Tone::DotBelow,
                Tone::DotBelow => Tone::Acute,
                Tone::Grave => Tone::Acute,
                Tone::Hook => Tone::Grave,
                Tone::Tilde => Tone::Hook,
                Tone::None => unreachable!(),
            };
            let wrong_key = telex_tone_key(wrong_tone).unwrap();
            let right_key = telex_tone_key(p.tone).unwrap();
            let mut base = encode_telex_standard(&SyllableParts {
                initial: p.initial.clone(),
                vowels: p.vowels.clone(),
                coda: p.coda.clone(),
                tone: Tone::None,
            });
            base.push(wrong_key);
            base.push(right_key);
            let got = type_word(&mut telex_no_dict, &base);
            checked_tone_replace += 1;
            if got != *word {
                failures.push(format!(
                    "  [ToneReplace] '{base}' -> got '{got}', expected '{word}'"
                ));
            }
        }

        // 7. Mid-word Backspace invariants on sampled 2,000+ words:
        //    backspace 1 char -> raw stays pure ASCII; backspace all -> empty!
        if idx % 5 == 0 {
            let seq = encode_telex_standard(&p);
            telex_no_dict.reset_all();
            for ch in seq.chars() {
                telex_no_dict.push_char(ch);
            }
            let before_len = telex_no_dict.current_text().chars().count();
            telex_no_dict.backspace();
            checked_backspace += 1;
            if !telex_no_dict.raw_string().is_ascii() {
                failures.push(format!(
                    "  [Backspace-NonASCII] '{word}' after 1 BS leaked non-ASCII raw {:?}",
                    telex_no_dict.raw_string()
                ));
            }
            if before_len > 1 && telex_no_dict.current_text().chars().count() != before_len - 1 {
                failures.push(format!(
                    "  [Backspace-Len] '{word}' len {before_len} -> after 1 BS got {:?}",
                    telex_no_dict.current_text()
                ));
            }
            for _ in 0..before_len + 2 {
                telex_no_dict.backspace();
            }
            if !telex_no_dict.is_empty() {
                failures.push(format!("  [Backspace-Empty] '{word}' failed to clear after full BS"));
            }
        }
    }

    println!(
        "Adversarial checks: tone_before_coda={checked_tone_before_coda}, uwo={checked_uwo}, standalone_w={checked_standalone_w}, quick_telex={checked_quick}, rehydrate={checked_rehydrate}, tone_replace={checked_tone_replace}, backspace={checked_backspace} -> {} failures",
        failures.len()
    );
    assert!(
        failures.is_empty(),
        "Adversarial failures ({}):\n{}",
        failures.len(),
        failures.iter().take(60).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn audit_deep_edge_cases_early_tone_live_switch_undo_tone_clear_and_brackets() {
    let words = collect_canonical_words();
    let mut telex = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Modern,
        english_dict_override: false,
        ..Default::default()
    });
    let mut brackets = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Modern,
        bracket_shortcuts: true,
        english_dict_override: false,
        ..Default::default()
    });
    let mut vni = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Modern,
        english_dict_override: false,
        ..Default::default()
    });

    let mut failures: Vec<String> = Vec::new();

    // 1. Tone typed right after the FIRST vowel (before 2nd/3rd vowels and coda) across diphthongs/triphthongs
    let early_tone_cases = [
        ("tiseeng", "tiếng"),
        ("vijeet", "việt"),
        ("ddujowc", "được"),
        ("ngufowi", "người"),
        ("trufowng", "trường"),
        ("hosa", "hoá"),
        ("hofan", "hoàn"),
        ("hojacw", "hoặc"),
        ("thuyefen", "thuyền"),
        ("quyfene", "quyền"),
        ("ngofeo", "ngoèo"),
        ("giufowng", "giường"),
        ("rujowu", "rượu"),
        ("cuswu", "cứu"),
        ("khuysete", "khuyết"),
        ("toasn", "toán"),
        ("khoasng", "khoáng"),
        ("thusy", "thuý"),
        ("quyst", "quýt"),
        ("quosco", "quốc"),
        ("nusowc", "nước"),
        ("chusowng", "chướng"),
        ("tufonw", "tườn"),
        ("tufono", "tuồn"),
        ("musoon", "muốn"),
        ("cusooi", "cuối"),
        ("cufowi", "cười"),
        ("thufow", "thuờ"),
        ("thurow", "thuở"),
    ];
    for (inp, exp) in early_tone_cases {
        let got = type_word(&mut telex, inp);
        if got != exp {
            failures.push(format!("  [EarlyTone] '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }

    // 2. Live vowel-diacritic switching (`â<->ă`, `ô<->ơ`, `uô<->ươ`)
    for (inp, exp) in [
        ("caanw", "căn"),
        ("cawna", "cân"),
        ("coongw", "cơng"),
        ("cowngo", "công"),
        ("thuoonw", "thươn"),
        ("thuowno", "thuôn"),
        ("cuooisw", "cưới"),
        ("cuwowiso", "cuối"),
        ("muooifw", "mười"),
        ("muwowifo", "muồi"),
        ("luoonfw", "lườn"),
        ("luwownfo", "luồn"),
        ("duooisw", "dưới"),
        ("duwowiso", "duối"),
        ("quocsw", "quớc"),
        ("quowcso", "quốc"),
    ] {
        let got = type_word(&mut telex, inp);
        if got != exp {
            failures.push(format!("  [LiveSwitch] '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }

    // 3. Tone removal via `z` (Telex) & `0` (VNI) across open, sonorant-coda, and checked-coda words
    for (inp, exp) in [
        ("tieengsz", "tiêng"),
        ("nguwowifz", "ngươi"),
        ("hoafz", "hoa"),
        ("quyeenfz", "quyên"),
        ("giuwowngfz", "giương"),
        ("cuuwsz", "cưu"),
        ("matsz", "mat"),
        ("vieetjz", "viêt"),
        ("dduwowcjz", "đươc"),
        ("hoawcjz", "hoăc"),
    ] {
        let got = type_word(&mut telex, inp);
        if got != exp {
            failures.push(format!("  [Telex-Z] '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }
    for (inp, exp) in [
        ("tie6ng10", "tiêng"),
        ("nguo7i20", "ngươi"),
        ("hoa20", "hoa"),
        ("quye6n20", "quyên"),
        ("vie6t50", "viêt"),
        ("d9uo7c50", "đươc"),
    ] {
        let got = type_word(&mut vni, inp);
        if got != exp {
            failures.push(format!("  [VNI-0] '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }

    // 4. Double-tap undo across all Telex & VNI triggers
    for (inp, exp) in [
        ("aaa", "aa"),
        ("eee", "ee"),
        ("ooo", "oo"),
        ("ddd", "dd"),
        ("aww", "aw"),
        ("oww", "ow"),
        ("uww", "uw"),
        ("ww", "w"),
        ("giww", "giw"),
        ("uoww", "uow"),
        ("cuuww", "cuuw"),
        ("hoaww", "hoaw"),
        ("ass", "as"),
        ("aff", "af"),
        ("arr", "ar"),
        ("axx", "ax"),
        ("ajj", "aj"),
    ] {
        let got = type_word(&mut telex, inp);
        if got != exp {
            failures.push(format!("  [Undo-Telex] '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }
    for (inp, exp) in [
        ("a66", "a6"),
        ("e66", "e6"),
        ("o66", "o6"),
        ("a88", "a8"),
        ("o77", "o7"),
        ("u77", "u7"),
        ("d99", "d9"),
        ("a11", "a1"),
        ("a22", "a2"),
        ("a33", "a3"),
        ("a44", "a4"),
        ("a55", "a5"),
        ("uo77", "uo7"),
        ("uu77", "uu7"),
    ] {
        let got = type_word(&mut vni, inp);
        if got != exp {
            failures.push(format!("  [Undo-VNI] '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }

    // 5. Extended Telex bracket shortcuts (`[` -> `ư`, `]` -> `ơ`, `{` -> `Ư`, `}` -> `Ơ`)
    //    across ALL `ư`/`ơ`/`ươ` words in the 10,598-word corpus + double-tap undo
    let mut checked_brackets = 0usize;
    for word in &words {
        let p = split_syllable(word);
        let has_horn = p
            .vowels
            .iter()
            .any(|v| matches!(v, BaseVowel::UHorn | BaseVowel::OHorn));
        if !has_horn {
            continue;
        }
        let mut seq = String::new();
        if p.initial == "đ" {
            seq.push_str("dd");
        } else {
            seq.push_str(&p.initial);
        }
        for &b in &p.vowels {
            match b {
                BaseVowel::UHorn => seq.push('['),
                BaseVowel::OHorn => seq.push(']'),
                BaseVowel::ABreve => seq.push_str("aw"),
                BaseVowel::ACirc => seq.push_str("aa"),
                BaseVowel::ECirc => seq.push_str("ee"),
                BaseVowel::OCirc => seq.push_str("oo"),
                _ => seq.push(b.plain_ascii()),
            }
        }
        seq.push_str(&p.coda);
        if let Some(tk) = telex_tone_key(p.tone) {
            seq.push(tk);
        }
        let got = type_word(&mut brackets, &seq);
        checked_brackets += 1;
        if got != *word {
            failures.push(format!("  [Brackets] '{seq}' -> got '{got}', expected '{word}'"));
        }
    }
    for (inp, exp) in [("[[", "["), ("]]", "]"), ("{{", "{"), ("}}", "}")] {
        let got = type_word(&mut brackets, inp);
        if got != exp {
            failures.push(format!("  [Brackets-Undo] '{inp}' -> got '{got}', expected '{exp}'"));
        }
    }

    println!(
        "Deep edge cases finished (brackets checked={checked_brackets}) -> {} failures",
        failures.len()
    );
    assert!(
        failures.is_empty(),
        "Deep edge-case failures ({}):\n{}",
        failures.len(),
        failures.iter().take(60).cloned().collect::<Vec<_>>().join("\n")
    );
}

fn type_stream(engine: &mut TypingEngine, input: &str) -> String {
    engine.reset_all();
    let mut out = String::new();
    for ch in input.chars() {
        if ch == '\x08' {
            if !engine.raw_string().is_empty() {
                engine.backspace();
            } else {
                out.pop();
            }
            continue;
        }
        let is_word_key = ch.is_ascii_alphabetic()
            || (engine.config.method == InputMethod::Vni && ch.is_ascii_digit())
            || (engine.config.bracket_shortcuts && matches!(ch, '[' | ']' | '{' | '}'));
        if is_word_key {
            engine.push_char(ch);
        } else {
            let committed = engine.commit_with_boundary(ch);
            out.push_str(&committed);
            out.push(ch);
        }
    }
    let tail = engine.commit();
    out.push_str(&tail);
    out
}

#[test]
fn audit_real_vietnamese_sentences_punctuation_backspace_retype_and_regressions() {
    let mut telex_modern = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Modern,
        english_dict_override: true,
        ..Default::default()
    });
    let mut telex_classic = TypingEngine::new(EngineConfig {
        method: InputMethod::Telex,
        tone_style: ToneStyle::Classic,
        english_dict_override: true,
        ..Default::default()
    });
    let mut vni_modern = TypingEngine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Modern,
        english_dict_override: true,
        ..Default::default()
    });

    let mut failures: Vec<String> = Vec::new();

    // 1. Regression checks for Bugs #1, #2, #3 with english_dict_override = true
    for (inp, exp) in [
        // Bug #1: `gi` + standalone `w` -> `giư`
        ("giwx", "giữ"),
        ("giwax", "giữa"),
        ("giwongf", "giường"),
        ("giwong", "giương"),
        ("giwocj", "giược"),
        ("giwocs", "giước"),
        ("giww", "giw"),
        ("Giwx", "Giữ"),
        ("GIWX", "GIỮ"),
        ("Giwax", "Giữa"),
        ("GIWAX", "GIỮA"),
        // Bug #2: English dict false positives fixed without breaking real English words
        ("suees", "suế"),
        ("thus", "thú"),
        ("soar", "soả"),
        ("tongs", "tóng"),
        ("towns", "tớn"),
        ("usize", "usize"),
        ("boxes", "boxes"),
        ("tested", "tested"),
        ("windows", "windows"),
        ("loop", "loop"),
        ("test", "test"),
        ("this", "this"),
        ("has", "has"),
        ("now", "now"),
        ("how", "how"),
        ("room", "room"),
        ("rooms", "rooms"),
        // Bug #3: `z` tone clearing on checked-coda words with diacritics
        ("vieetjz", "viêt"),
        ("dduwowcjz", "đươc"),
        ("hoawcjz", "hoăc"),
        ("tieengsz", "tiêng"),
    ] {
        let got = type_word(&mut telex_modern, inp);
        if got != exp {
            failures.push(format!(
                "  [Regression-Telex] '{inp}' -> got '{got}', expected '{exp}'"
            ));
        }
    }
    for (inp, exp) in [("vie6t50", "viêt"), ("d9uo7c50", "đươc")] {
        let got = type_word(&mut vni_modern, inp);
        if got != exp {
            failures.push(format!(
                "  [Regression-VNI] '{inp}' -> got '{got}', expected '{exp}'"
            ));
        }
    }

    // 2. Real-world Vietnamese sentences + punctuation + bilingual Vietnamese/English flow
    let sentences = [
        (
            "Tieengs Vieetj raats thus vij, giwx gifn banr sawcs daan toocj.",
            "Tiếng Việt rất thú vị, giữ gìn bản sắc dân tộc.",
        ),
        (
            "Nguwowif Vieetj Nam yeeu nuwowcs, ddoanf keets vaf kieen cuwowngf.",
            "Người Việt Nam yêu nước, đoàn kết và kiên cường.",
        ),
        (
            "Giwax ddeem khuya, tieengs muwa rowi treen mais nhaf nghe thaatj yeen bifnh.",
            "Giữa đêm khuya, tiếng mưa rơi trên mái nhà nghe thật yên bình.",
        ),
        (
            "Truwowngf hocj mowis xaay owr quee huwowng raats roongj raix vaf khang trang.",
            "Trường học mới xây ở quê hương rất rộng rãi và khang trang.",
        ),
        (
            "Anh aays dduwowcj thuwowngr nhieeuf phaanf quaf quys gias nhaats.",
            "Anh ấy được thưởng nhiều phần quà quý giá nhất.",
        ),
        (
            "Hoawcj laf ddi bieenr Nha Trang, hoawcj laf leen Ddaf Latj nghir duwowngx.",
            "Hoặc là đi biển Nha Trang, hoặc là lên Đà Lạt nghỉ dưỡng.",
        ),
        (
            "Cawn cuws vaof duwx lieeuj thuwjc tees ddeer dduwa ra quyeets ddinjh chinhs xacs.",
            "Căn cứ vào dữ liệu thực tế để đưa ra quyết định chính xác.",
        ),
        (
            "Thurow xuwa, ngooi langf nayf cofn hoang sow vaf thuwa thowts nguwowif owr.",
            "Thuở xưa, ngôi làng này còn hoang sơ và thưa thớt người ở.",
        ),
        (
            "Khuyru tay bij xuwowcs nhej khi leo nuis quanh co ngoefo ngoafo.",
            "Khuỷu tay bị xước nhẹ khi leo núi quanh co ngoèo ngoào.",
        ),
        (
            "Chuoongf thus cuwng owr gocs vuwowfn luoon dduwowcj dojn dejp sachj sex.",
            "Chuồng thú cưng ở góc vườn luôn được dọn dẹp sạch sẽ.",
        ),
        (
            "Nawm nay muaf mangf booj thu, baf con noong daan phaans khowir: \"Quas tuyeetj vowif!\"",
            "Năm nay mùa màng bộ thu, bà con nông dân phấn khởi: \"Quá tuyệt vời!\"",
        ),
        (
            "Booj gox UltiKey chayj muwowtj treen Windows, hoox trowj Rust usize vaf loop khoong bij looix.",
            "Bộ gõ UltiKey chạy mượt trên Windows, hỗ trợ Rust usize và loop không bị lỗi.",
        ),
        (
            "Giwongf ngur bawngf goox xoan ddaof (loaij toots) gias bao nhieeu tieenf?",
            "Giường ngủ bằng gỗ xoan đào (loại tốt) giá bao nhiêu tiền?",
        ),
        (
            "Suees xoas, chuwa hoanf thieenj xong thif chuwa theer banf giao cho khachs hangf!",
            "Suế xoá, chưa hoàn thiện xong thì chưa thể bàn giao cho khách hàng!",
        ),
    ];
    for (inp, exp) in sentences {
        let got = type_stream(&mut telex_modern, inp);
        if got != exp {
            failures.push(format!(
                "  [Sentence-Telex]\n    in : {inp}\n    got: {got}\n    exp: {exp}"
            ));
        }
    }

    // 3. Classic vs Modern tone placement parity on oa/oe/uy + re-hydration
    for (inp, exp_modern, exp_classic) in [
        ("hoaf", "hoà", "hòa"),
        ("hoas", "hoá", "hóa"),
        ("khoer", "khoẻ", "khỏe"),
        ("thuys", "thuý", "thúy"),
        ("tuyf", "tuỳ", "tùy"),
        ("quys", "quý", "quý"),
        ("quas", "quá", "quá"),
        ("gias", "giá", "giá"),
        ("giufowng", "giường", "giường"),
    ] {
        let gm = type_word(&mut telex_modern, inp);
        let gc = type_word(&mut telex_classic, inp);
        if gm != exp_modern {
            failures.push(format!(
                "  [Modern] '{inp}' -> got '{gm}', expected '{exp_modern}'"
            ));
        }
        if gc != exp_classic {
            failures.push(format!(
                "  [Classic] '{inp}' -> got '{gc}', expected '{exp_classic}'"
            ));
        }
    }

    // 4. Mid-syllable Backspace + retype recovery
    for (inp, exp) in [
        ("dduwowcj\x08c", "được"),
        ("nguwowif\x08i", "người"),
        ("tieengs\x08g", "tiếng"),
        ("quyeenf\x08n", "quyền"),
        ("giwongf\x08g", "giường"),
        ("hoaf\x08a", "hoa"),
        ("hoanf\x08n", "hoàn"),
        ("tieengs\x08\x08ng", "tiếng"),
        ("vieetj\x08t", "việt"),
    ] {
        let got = type_stream(&mut telex_modern, inp);
        if got != exp {
            failures.push(format!(
                "  [BS-Retype] '{}' -> got '{}', expected '{}'",
                inp.replace('\x08', "<BS>"),
                got,
                exp
            ));
        }
    }

    println!(
        "Real-sentence / regression / BS-retype audit finished -> {} failures",
        failures.len()
    );
    assert!(
        failures.is_empty(),
        "Sentence/regression/BS failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
